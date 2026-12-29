"""Inert GitHub Release fixtures. Never read a signing key or execute a package."""

from base64 import b64encode
from dataclasses import dataclass
from xml.etree import ElementTree as ET

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

RELEASES = "https://github.com/narumiruna/mangameeya-rust/releases/"
NAMESPACE = "http://www.andymatuschak.org/xml-namespaces/sparkle"
ET.register_namespace("sparkle", NAMESPACE)
S = "{" + NAMESPACE + "}"
NOTES = "更新 <b>notes</b> & fixes"
VERSION = "1.0.1"


@dataclass(frozen=True)
class Target:
    name: str
    suffix: str
    minimum: str

    @property
    def feed(self):
        return f"appcast-{self.name}.xml"

    @property
    def package(self):
        return f"MangaMeeya-Rust_{VERSION}_{self.suffix}"

    @property
    def url(self):
        return f"{RELEASES}download/v{VERSION}/{self.package}"


WINDOWS = Target("windows-x64", "windows-setup.exe", "10.0.0")
ARM = Target("macos-arm64", "aarch64-apple-darwin.zip", "12.0")
INTEL = Target("macos-x86_64", "x86_64-apple-darwin.zip", "12.0")
TARGETS = (WINDOWS, ARM, INTEL)


def encoded(data):
    return b64encode(data).decode("ascii")


def appcast(target, payload, key):
    rss = ET.Element("rss", version="2.0")
    item = ET.SubElement(ET.SubElement(rss, "channel"), "item")
    ET.SubElement(item, "title").text = VERSION
    ET.SubElement(item, S + "version").text = VERSION
    ET.SubElement(item, S + "minimumSystemVersion").text = target.minimum
    ET.SubElement(item, "description", {S + "format": "plain-text"}).text = NOTES
    enclosure = ET.SubElement(
        item,
        "enclosure",
        {
            "url": target.url,
            "length": str(len(payload)),
            "type": "application/octet-stream",
            S + "edSignature": encoded(key.sign(payload)),
        },
    )
    if target == WINDOWS:
        enclosure.set(S + "os", target.name)
    xml = ET.tostring(rss, encoding="utf-8", xml_declaration=True) + b"\n"
    if target == WINDOWS:
        return xml  # WinSparkle verifies the package, not the XML.
    # Sparkle 2.10.1 signs the bytes before its trailing signature comment.
    return xml + (
        f"<!-- sparkle-signatures:\nedSignature: {encoded(key.sign(xml))}\nlength: {len(xml)}\n-->\n"
    ).encode("ascii")


def release():
    key = Ed25519PrivateKey.generate()
    packages = {}
    feeds = {}
    for target in TARGETS:
        # WinSparkle also checks the SDK's verified digest against the known SHA-256 of abc.
        payload = b"abc" if target == WINDOWS else f"inert fixture: {target.package}\n".encode("ascii")
        packages[target.package] = payload
        feeds[target.feed] = appcast(target, payload, key)
        if target != WINDOWS:
            packages[target.package.removesuffix("zip") + "dmg"] = b"manual installation only"
    return key.public_key(), packages, feeds
