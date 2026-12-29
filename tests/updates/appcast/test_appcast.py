# /// script
# requires-python = ">=3.13"
# dependencies = ["cryptography==51.0.1"]
# ///
"""Check release bytes over loopback TLS; pass the same inputs to both native SDKs."""

import ssl
import sys
import unittest
from base64 import b64decode
from contextlib import contextmanager
from datetime import UTC, datetime, timedelta
from http.client import IncompleteRead
from http.server import BaseHTTPRequestHandler, HTTPServer
from ipaddress import ip_address
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Thread
from urllib.error import HTTPError, URLError
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, HTTPSHandler, ProxyHandler, build_opener
from xml.etree import ElementTree as ET

from cryptography import x509
from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec
from fixture import ARM, INTEL, NOTES, RELEASES, TARGETS, VERSION, WINDOWS, S, encoded, release

ROOT = urlsplit(RELEASES).path
PINNED = f"{ROOT}download/v{VERSION}/"


def tls_contexts():
    # Trust this certificate only for this test client. Do not edit the system trust store.
    key = ec.generate_private_key(ec.SECP256R1())
    now = datetime.now(UTC)
    name = x509.Name([x509.NameAttribute(x509.NameOID.COMMON_NAME, "release fixture")])
    cert = (
        x509.CertificateBuilder()
        .subject_name(name)
        .issuer_name(name)
        .public_key(key.public_key())
        .serial_number(x509.random_serial_number())
        .not_valid_before(now - timedelta(minutes=1))
        .not_valid_after(now + timedelta(hours=1))
        .add_extension(x509.SubjectAlternativeName([x509.IPAddress(ip_address("127.0.0.1"))]), False)
        .sign(key, hashes.SHA256())
    )
    pem = cert.public_bytes(serialization.Encoding.PEM)
    server = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    with TemporaryDirectory() as directory:
        chain = Path(directory) / "server.pem"
        chain.write_bytes(
            pem
            + key.private_bytes(
                serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8, serialization.NoEncryption()
            )
        )
        server.load_cert_chain(chain)
    return server, ssl.create_default_context(cadata=pem.decode("ascii"))


@contextmanager
def github(assets, *, interrupt_once=None):
    requests = []
    redirects = {f"{ROOT}latest/download/{t.feed}": PINNED + t.feed for t in TARGETS}
    redirects.update({PINNED + name: "/assets/" + name for name in assets})

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_GET(self):
            requests.append(self.path)
            if self.path in redirects:
                self.send_response(302)
                self.send_header("Location", redirects[self.path])
                self.end_headers()
            elif self.path.startswith("/assets/") and self.path[8:] in assets:
                data = assets[self.path[8:]]
                self.send_response(200)
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                if self.path == interrupt_once and requests.count(self.path) == 1:
                    data = data[:-1]
                self.wfile.write(data)
            else:
                self.send_error(404)

    server_tls, client_tls = tls_contexts()
    with HTTPServer(("127.0.0.1", 0), Handler) as server:
        server.socket = server_tls.wrap_socket(server.socket, server_side=True)
        origin = f"https://127.0.0.1:{server.server_port}"

        class LoopbackOnly(HTTPRedirectHandler):
            def redirect_request(self, req, fp, code, msg, headers, newurl):
                if not newurl.startswith(origin + "/"):
                    raise ValueError("redirect leaves the isolated fixture")
                return super().redirect_request(req, fp, code, msg, headers, newurl)

        def get(path, trust=client_tls):
            opener = build_opener(ProxyHandler({}), LoopbackOnly(), HTTPSHandler(context=trust))
            with opener.open(origin + path, timeout=5) as response:
                return response.read()

        thread = Thread(target=server.serve_forever, args=(0.02,))
        thread.start()
        try:
            yield get, requests, redirects
        finally:
            server.shutdown()
            thread.join()


def check_feed(target, xml, public):
    """Test oracle for the exact B release, not a general update client."""
    if target != WINDOWS:
        content, marker, footer = xml.rpartition(b"<!-- sparkle-signatures:\n")
        if not marker or not footer.endswith(f"\nlength: {len(content)}\n-->\n".encode()):
            raise ValueError("missing or invalid feed signature block")
        signature = footer.splitlines()[0].removeprefix(b"edSignature: ")
        public.verify(b64decode(signature, validate=True), content)
        xml = content
    root = ET.fromstring(xml)
    (item,) = root.findall("./channel/item")
    (enclosure,) = item.findall("enclosure")
    (description,) = item.findall("description")
    if (
        item.findtext(S + "version") != VERSION
        or item.findtext(S + "minimumSystemVersion") != target.minimum
        or enclosure.get("url") != target.url
        or not enclosure.get(S + "edSignature")
        or enclosure.get(S + "os") != (target.name if target == WINDOWS else None)
        or description.get(S + "format") != "plain-text"
        or description.text != NOTES
        or len(description)
    ):
        raise ValueError("release metadata mismatch")
    return enclosure


def check_bytes(enclosure, payload, public):
    if not payload or enclosure.get("length") != str(len(payload)):
        raise ValueError("wrong payload length")
    public.verify(b64decode(enclosure.get(S + "edSignature"), validate=True), payload)


def pending_feeds(packages, feeds, public, remote):
    """Offline publication rehearsal only. Compare bytes, not names or upload order."""
    required = {t.package for t in TARGETS} | {
        f"MangaMeeya-Rust_{VERSION}_{arch}-apple-darwin.dmg" for arch in ("aarch64", "x86_64")
    }
    if packages.keys() != required or any(
        not data or remote.get(name) != data for name, data in packages.items()
    ):
        raise ValueError("missing or different release package")
    pending = []
    for target in TARGETS:
        xml = feeds[target.feed]
        check_bytes(check_feed(target, xml, public), remote[target.package], public)
        if target.feed not in remote:
            pending.append(target.feed)
        elif remote[target.feed] != xml:
            raise ValueError("cannot replace an existing appcast")
    return pending


def fetch(get, target, public):
    feed = get(f"{ROOT}latest/download/{target.feed}")
    enclosure = check_feed(target, feed, public)
    # Use the validated release path, but never connect to an authority from XML.
    payload = get(urlsplit(enclosure.get("url")).path)
    check_bytes(enclosure, payload, public)
    return feed, payload


class ReleaseFeedTests(unittest.TestCase):
    def setUp(self):
        self.public, self.packages, self.feeds = release()

    def test_latest_resolves_to_one_version_then_exact_assets(self):
        with github(self.packages | self.feeds) as (get, requests, _):
            for target in TARGETS:
                with self.subTest(target=target.name):
                    requests.clear()
                    feed, payload = fetch(get, target, self.public)
                    self.assertEqual(feed, self.feeds[target.feed])
                    self.assertEqual(
                        requests,
                        [
                            f"{ROOT}latest/download/{target.feed}",
                            PINNED + target.feed,
                            "/assets/" + target.feed,
                            PINNED + target.package,
                            "/assets/" + target.package,
                        ],
                    )
                    self.assertEqual(payload, self.packages[target.package])

    def test_only_missing_feeds_after_all_five_packages_match(self):
        def pending(remote):
            return pending_feeds(self.packages, self.feeds, self.public, remote)

        self.assertCountEqual(pending(self.packages), self.feeds)
        wrong_batch = self.packages.copy()
        wrong_batch["unexpected.dmg"] = wrong_batch.pop(next(n for n in wrong_batch if n.endswith(".dmg")))
        with self.assertRaisesRegex(ValueError, "release package"):
            pending_feeds(wrong_batch, self.feeds, self.public, wrong_batch)
        for name, data in self.packages.items():
            with self.subTest(package=name):
                partial = self.packages.copy()
                del partial[name]
                with self.assertRaisesRegex(ValueError, "release package"):
                    pending(partial)
                with self.assertRaisesRegex(ValueError, "release package"):
                    pending(self.packages | {name: b"X" + data[1:]})
        remote = self.packages | {ARM.feed: self.feeds[ARM.feed]}
        self.assertCountEqual(pending(remote), [INTEL.feed, WINDOWS.feed])
        self.assertEqual(pending(remote | self.feeds), [])
        with self.assertRaisesRegex(ValueError, "cannot replace"):
            pending(remote | {INTEL.feed: b"older appcast"})
        rebuilt = self.packages | {WINDOWS.package: b"xyz"}
        with self.assertRaises(InvalidSignature):
            pending_feeds(rebuilt, self.feeds, self.public, rebuilt)

    def test_missing_feed_and_payload_do_not_retry_or_use_a_dmg(self):
        assets = self.packages.copy()
        with github(assets) as (get, requests, _):
            for target in TARGETS:
                requests.clear()
                with self.assertRaises(HTTPError) as error:
                    fetch(get, target, self.public)
                self.assertEqual(error.exception.code, 404)
                self.assertEqual(len(requests), 2)
        for target in TARGETS:
            del assets[target.package]
        with github(assets | self.feeds) as (get, requests, _):
            with self.assertRaises(HTTPError) as error:
                fetch(get, ARM, self.public)
            self.assertEqual(error.exception.code, 404)
            self.assertEqual(requests[-1], PINNED + ARM.package)

    def test_no_downgrade_or_redirect_outside_loopback(self):
        with github(self.packages | self.feeds) as (get, requests, redirects):
            with self.assertRaises(URLError) as error:
                get(PINNED + ARM.feed, ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT))
            self.assertIsInstance(error.exception.reason, ssl.SSLCertVerificationError)
            for url in ("http://127.0.0.1/invalid", "https://unexpected.invalid/asset"):
                redirects[PINNED + ARM.feed] = url
                with self.assertRaisesRegex(ValueError, "redirect leaves"):
                    get(PINNED + ARM.feed)
            self.assertEqual(requests, [PINNED + ARM.feed] * 2)
            fetch(get, INTEL, self.public)

    def test_interrupted_download_then_explicit_retry(self):
        path = "/assets/" + WINDOWS.package
        with github(self.packages | self.feeds, interrupt_once=path) as (get, requests, _):
            with self.assertRaises(IncompleteRead):
                fetch(get, WINDOWS, self.public)
            self.assertEqual(requests.count(path), 1)
            _, payload = fetch(get, WINDOWS, self.public)
            self.assertEqual(payload, self.packages[WINDOWS.package])
            self.assertEqual(requests.count(path), 2)

    def test_invalid_package_or_key(self):
        other_key, _, _ = release()
        for target in TARGETS:
            feed, payload = self.feeds[target.feed], self.packages[target.package]
            for data, key in (
                (payload[:-1], self.public),
                (b"X" + payload[1:], self.public),
                (payload, other_key),
                (b"", self.public),
            ):
                with (
                    self.subTest(target=target.name, length=len(data)),
                    self.assertRaises((InvalidSignature, ValueError)),
                ):
                    check_bytes(check_feed(target, feed, self.public), data, key)

    def test_rejects_unexpected_metadata_or_signature(self):
        for target in TARGETS:
            feed = self.feeds[target.feed]
            for old, new in (
                (b">1.0.1</sparkle:version>", b">1.0.0</sparkle:version>"),
                (b"1.0.1", b"0.9.9"),
                (b"1.0.1", b"1.0.2-beta"),
                (b"1.0.1", b"1.0.2"),
                (b"github.com", b"unexpected.invalid"),
                (b"plain-text", b"html"),
                (b"sparkle:edSignature", b"absent"),
                (b"minimumSystemVersion", b"ignored"),
                (target.package.encode(), b"other.zip"),
            ):
                with self.subTest(target=target.name, replacement=new):
                    changed = feed.replace(old, new)
                    self.assertNotEqual(feed, changed)
                    with self.assertRaises((InvalidSignature, ValueError)):
                        check_feed(target, changed, self.public)
        with self.assertRaises(ValueError):
            check_feed(INTEL, self.feeds[ARM.feed], self.public)


def export_fixture(name, directory):
    target = {t.name: t for t in TARGETS}[name]
    public, packages, feeds = release()
    with github(packages | feeds) as (get, _, _):
        feed, payload = fetch(get, target, public)
    directory.mkdir(mode=0o700)
    (directory / "feed.xml").write_bytes(feed)
    (directory / "payload.bin").write_bytes(payload)
    (directory / "public.b64").write_text(encoded(public.public_bytes_raw()), encoding="ascii")


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "--sdk-input":
        export_fixture(sys.argv[2], Path(sys.argv[3]))
    else:
        unittest.main()
