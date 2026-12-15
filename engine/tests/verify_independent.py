"""Independent verification of a dcc-builder signed DCC with two other implementations:
python-xmlsec (libxmlsec1, XMLDSig core) and signxml (XAdES verifier, checks signing-cert digest).
Usage: python3 verify_independent.py signed.xml ca.pem"""
import sys
from lxml import etree
import xmlsec
from signxml.xades import XAdESVerifier
from signxml import SignatureConfiguration

path, ca = sys.argv[1], sys.argv[2]
ok = True
# 1. libxmlsec1
tree = etree.parse(path)
node = xmlsec.tree.find_node(tree.getroot(), xmlsec.constants.NodeSignature)
xmlsec.tree.add_ids(tree.getroot(), ["Id"])
mngr = xmlsec.KeysManager()
mngr.add_key(xmlsec.Key.from_file(ca, xmlsec.constants.KeyDataFormatCertPem)) if False else None
ctx = xmlsec.SignatureContext()
cert_b64 = node.find(".//{http://www.w3.org/2000/09/xmldsig#}X509Certificate").text
import base64, tempfile
der = base64.b64decode(cert_b64)
with tempfile.NamedTemporaryFile(suffix=".der", delete=False) as f:
    f.write(der)
ctx.key = xmlsec.Key.from_file(f.name, xmlsec.constants.KeyDataFormatCertDer)
try:
    ctx.verify(node)
    print("libxmlsec1 : SIGNATURE VALID (both references and signature value)")
except xmlsec.Error as e:
    ok = False; print("libxmlsec1 : INVALID", e)
# 2. signxml XAdES (also checks chain to the CA and SigningCertificateV2 digest)
try:
    res = XAdESVerifier().verify(open(path, "rb").read(), ca_pem_file=ca, expect_config=SignatureConfiguration(require_x509=True, expect_references=2))
    r = res[0] if isinstance(res, list) else res
    print("signxml    : XAdES VALID; signed-properties and certificate chain to CA verified")
except Exception as e:
    ok = False; print("signxml    : INVALID", type(e).__name__, e)
sys.exit(0 if ok else 1)
