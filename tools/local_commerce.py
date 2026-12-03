"""Create signing fixtures exclusively under the ignored .build directory for Windows QA."""

import base64
import datetime as dt
import ipaddress
import json
from pathlib import Path
from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization as ser
from cryptography.hazmat.primitives.asymmetric import ed25519, rsa
from cryptography.hazmat.primitives.serialization import pkcs12
from cryptography.x509.oid import ExtendedKeyUsageOID, NameOID

DIR = Path(__file__).resolve().parents[1] / ".build/local-commerce"
DIR.mkdir(parents=True, exist_ok=True)


def b64(raw):
    return base64.urlsafe_b64encode(raw).rstrip(b"=")


issuer = DIR / "issuer.pem"
if issuer.exists():
    key = ser.load_pem_private_key(issuer.read_bytes(), None)
else:
    key = ed25519.Ed25519PrivateKey.generate()
    issuer.write_bytes(
        key.private_bytes(ser.Encoding.PEM, ser.PrivateFormat.PKCS8, ser.NoEncryption())
    )
(DIR / "license.pub").write_bytes(b64(key.public_key().public_bytes_raw()))
now = dt.datetime.now(dt.timezone.utc)
claims = json.dumps(
    dict(
        version=1,
        product="coffre-desktop",
        transaction="txn_local_qa",
        issued=int(now.timestamp()),
        updatesUntil=int(now.timestamp()) + 365 * 86400,
    )
).encode()
(DIR / "licence-test.txt").write_bytes(b64(claims) + b"." + b64(key.sign(claims)))
if not (DIR / "signer.pfx").exists():
    rootkey = rsa.generate_private_key(public_exponent=65537, key_size=2048)
    name = x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, "Coffre QA locale")])

    def builder(subject, pub):
        return (
            x509.CertificateBuilder()
            .subject_name(subject)
            .issuer_name(name)
            .public_key(pub)
            .serial_number(x509.random_serial_number())
            .not_valid_before(now - dt.timedelta(days=1))
            .not_valid_after(now + dt.timedelta(days=365))
        )

    root = (
        builder(name, rootkey.public_key())
        .add_extension(x509.BasicConstraints(True, 0), True)
        .sign(rootkey, hashes.SHA256())
    )
    (DIR / "ca.pem").write_bytes(root.public_bytes(ser.Encoding.PEM))
    for label, usage in [
        ("localhost", ExtendedKeyUsageOID.SERVER_AUTH),
        ("Coffre development", ExtendedKeyUsageOID.CODE_SIGNING),
    ]:
        priv = rsa.generate_private_key(public_exponent=65537, key_size=2048)
        cert = builder(
            x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, label)]),
            priv.public_key(),
        ).add_extension(x509.ExtendedKeyUsage([usage]), False)
        if label == "localhost":
            cert = cert.add_extension(
                x509.SubjectAlternativeName(
                    [x509.IPAddress(ipaddress.ip_address("127.0.0.1"))]
                ),
                False,
            )
            (DIR / "tls.pem").write_bytes(
                cert.sign(rootkey, hashes.SHA256()).public_bytes(ser.Encoding.PEM)
            )
            (DIR / "tls.key").write_bytes(
                priv.private_bytes(
                    ser.Encoding.PEM, ser.PrivateFormat.PKCS8, ser.NoEncryption()
                )
            )
        else:
            (DIR / "signer.pfx").write_bytes(
                pkcs12.serialize_key_and_certificates(
                    b"Coffre QA",
                    priv,
                    cert.sign(rootkey, hashes.SHA256()),
                    [root],
                    ser.NoEncryption(),
                )
            )
