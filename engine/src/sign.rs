//! XAdES-BES enveloped signature (XMLDSig, RSA-SHA256) for DCCs written by this engine.
//!
//! dcc-builder writes every DCC in Canonical XML 1.0 form, so the bytes of the root element
//! *are* its canonical form; the document digest is computed over exactly those bytes.
//! SignedInfo and SignedProperties use Exclusive C14N and are composed directly in their
//! canonical form. Independent verifiers (xmlsec, signxml) re-derive all of this from the file.

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use rsa::pkcs1::DecodeRsaPrivateKey;
use rsa::pkcs8::{DecodePrivateKey, EncodePublicKey};
use rsa::sha2::{Digest, Sha256};
use rsa::PrivateKey;
use x509_cert::der::{Decode, DecodePem, Encode};
use x509_cert::Certificate;

const DS: &str = "http://www.w3.org/2000/09/xmldsig#";
const XADES: &str = "http://uri.etsi.org/01903/v1.3.2#";
const SHA256: &str = "http://www.w3.org/2001/04/xmlenc#sha256";
const RSA_SHA256: &str = "http://www.w3.org/2001/04/xmldsig-more#rsa-sha256";
const EXC_C14N: &str = "http://www.w3.org/2001/10/xml-exc-c14n#";
const C14N: &str = "http://www.w3.org/TR/2001/REC-xml-c14n-20010315";
const ENVELOPED: &str = "http://www.w3.org/2000/09/xmldsig#enveloped-signature";
const ROOT_OPEN: &str = "<dcc:digitalCalibrationCertificate";
const ROOT_CLOSE: &str = "</dcc:digitalCalibrationCertificate>";

pub struct SignerInfo {
    pub subject: String,
    pub issuer: String,
    pub serial: String,
    pub not_after: String,
}

pub struct Signer {
    key: PrivateKey,
    cert_der: Vec<u8>,
    pub info: SignerInfo,
}

pub struct Signed {
    pub xml: String,
    pub signing_time: String,
}

fn b64sha(data: &[u8]) -> String {
    B64.encode(Sha256::digest(data))
}

/// Current UTC time as xs:dateTime (YYYY-MM-DDThh:mm:ssZ) and nanoseconds, from the system clock.
fn utc_now() -> (String, u128) {
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let secs = d.as_secs() as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // civil-from-days (Howard Hinnant), proleptic Gregorian
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    (
        format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60),
        d.as_nanos(),
    )
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn cert_info(cert: &Certificate) -> SignerInfo {
    let t = cert.tbs_certificate();
    SignerInfo {
        subject: t.subject().to_string(),
        issuer: t.issuer().to_string(),
        serial: hex(t.serial_number().as_bytes()),
        not_after: t.validity().not_after.to_string(),
    }
}

fn read_cert(bytes: &[u8]) -> Result<Certificate, String> {
    if bytes.starts_with(b"-----") {
        Certificate::from_pem(bytes).map_err(|e| format!("certificate: cannot read PEM ({e})"))
    } else {
        Certificate::from_der(bytes).map_err(|e| format!("certificate: cannot read DER ({e})"))
    }
}

impl Signer {
    /// Load an RSA private key (PKCS#8 or PKCS#1 PEM; encrypted PKCS#8 with DCC_KEY_PASSWORD)
    /// and its X.509 certificate; refuse mismatched pairs and certificates not valid now.
    pub fn load(key_path: &std::path::Path, cert_path: &std::path::Path) -> Result<Signer, String> {
        let kpem = std::fs::read_to_string(key_path).map_err(|e| format!("key file: {e}"))?;
        let key = if kpem.contains("ENCRYPTED PRIVATE KEY") {
            let pw = std::env::var("DCC_KEY_PASSWORD")
                .map_err(|_| "the private key is password-protected: set the DCC_KEY_PASSWORD environment variable".to_string())?;
            PrivateKey::from_pkcs8_encrypted_pem(&kpem, pw.as_bytes())
                .map_err(|_| "cannot decrypt the private key (wrong DCC_KEY_PASSWORD?)".to_string())?
        } else if kpem.contains("BEGIN RSA PRIVATE KEY") {
            PrivateKey::from_pkcs1_pem(&kpem).map_err(|e| format!("key file: {e}"))?
        } else if kpem.contains("BEGIN PRIVATE KEY") {
            PrivateKey::from_pkcs8_pem(&kpem).map_err(|e| format!("key file: not an RSA key or unreadable ({e})"))?
        } else {
            return Err("key file: expected a PEM private key (RSA). Convert a .pfx with: openssl pkcs12 -in id.pfx -nocerts -out key.pem".into());
        };
        let cbytes = std::fs::read(cert_path).map_err(|e| format!("certificate file: {e}"))?;
        let cert = read_cert(&cbytes)?;
        let cert_der = cert.to_der().map_err(|e| e.to_string())?;
        let spki = cert
            .tbs_certificate()
            .subject_public_key_info()
            .to_der()
            .map_err(|e| e.to_string())?;
        let pubder = key.to_public_key().to_public_key_der().map_err(|e| e.to_string())?;
        if spki != pubder.as_bytes() {
            return Err("the private key does not belong to this certificate".into());
        }
        let v = cert.tbs_certificate().validity();
        let now = std::time::SystemTime::now();
        if now < v.not_before.to_system_time() {
            return Err(format!("certificate is not valid yet (valid from {})", v.not_before));
        }
        if now > v.not_after.to_system_time() {
            return Err(format!("certificate expired on {}", v.not_after));
        }
        let info = cert_info(&cert);
        Ok(Signer { key, cert_der, info })
    }

    /// Sign a DCC produced by this engine. `xml` must be exactly the engine's output.
    pub fn sign(&self, xml: &str) -> Result<Signed, String> {
        let start = xml.find(ROOT_OPEN).ok_or("not a DCC")?;
        let close = xml.rfind(ROOT_CLOSE).ok_or("not a DCC")?;
        if xml[start..].contains("<ds:Signature") {
            return Err("document is already signed".into());
        }
        let root = &xml[start..close + ROOT_CLOSE.len()];
        let doc_digest = b64sha(root.as_bytes());
        let (signing_time, nanos) = utc_now();
        let id = hex(&Sha256::digest(format!("{doc_digest}{nanos}").as_bytes())[..8]);
        let cert_digest = b64sha(&self.cert_der);

        // SignedProperties, already in exclusive-canonical form
        let sp = format!(
            "<xades:SignedProperties xmlns:xades=\"{XADES}\" Id=\"xades-{id}\"><xades:SignedSignatureProperties>\
<xades:SigningTime>{signing_time}</xades:SigningTime><xades:SigningCertificateV2><xades:Cert><xades:CertDigest>\
<ds:DigestMethod xmlns:ds=\"{DS}\" Algorithm=\"{SHA256}\"></ds:DigestMethod><ds:DigestValue xmlns:ds=\"{DS}\">{cert_digest}</ds:DigestValue>\
</xades:CertDigest></xades:Cert></xades:SigningCertificateV2></xades:SignedSignatureProperties>\
<xades:SignedDataObjectProperties><xades:DataObjectFormat ObjectReference=\"#ref-doc-{id}\"><xades:MimeType>text/xml</xades:MimeType>\
</xades:DataObjectFormat></xades:SignedDataObjectProperties></xades:SignedProperties>"
        );
        let sp_digest = b64sha(sp.as_bytes());

        // SignedInfo, already in exclusive-canonical form
        let si = format!(
            "<ds:SignedInfo xmlns:ds=\"{DS}\"><ds:CanonicalizationMethod Algorithm=\"{EXC_C14N}\"></ds:CanonicalizationMethod>\
<ds:SignatureMethod Algorithm=\"{RSA_SHA256}\"></ds:SignatureMethod>\
<ds:Reference Id=\"ref-doc-{id}\" URI=\"\"><ds:Transforms><ds:Transform Algorithm=\"{ENVELOPED}\"></ds:Transform>\
<ds:Transform Algorithm=\"{C14N}\"></ds:Transform></ds:Transforms><ds:DigestMethod Algorithm=\"{SHA256}\"></ds:DigestMethod>\
<ds:DigestValue>{doc_digest}</ds:DigestValue></ds:Reference>\
<ds:Reference Type=\"http://uri.etsi.org/01903#SignedProperties\" URI=\"#xades-{id}\"><ds:Transforms>\
<ds:Transform Algorithm=\"{EXC_C14N}\"></ds:Transform></ds:Transforms><ds:DigestMethod Algorithm=\"{SHA256}\"></ds:DigestMethod>\
<ds:DigestValue>{sp_digest}</ds:DigestValue></ds:Reference></ds:SignedInfo>"
        );
        let sigval = self
            .key
            .pkcs1v15_sign::<Sha256>(si.as_bytes())
            .map_err(|e| format!("signing failed: {e}"))?;
        // self-check before writing anything
        self.key
            .to_public_key()
            .pkcs1v15_verify::<Sha256>(si.as_bytes(), &sigval)
            .map_err(|_| "internal self-check of the signature failed".to_string())?;

        let sig = format!(
            "<ds:Signature xmlns:ds=\"{DS}\" Id=\"sig-{id}\">{si}<ds:SignatureValue Id=\"sigval-{id}\">{}</ds:SignatureValue>\
<ds:KeyInfo><ds:X509Data><ds:X509Certificate>{}</ds:X509Certificate></ds:X509Data></ds:KeyInfo>\
<ds:Object><xades:QualifyingProperties xmlns:xades=\"{XADES}\" Target=\"#sig-{id}\">{sp}</xades:QualifyingProperties></ds:Object></ds:Signature>",
            B64.encode(&sigval),
            B64.encode(&self.cert_der)
        );
        let mut out = String::with_capacity(xml.len() + sig.len() + 1);
        out.push_str(&xml[..close]);
        out.push_str(&sig);
        out.push_str(&xml[close..]);
        Ok(Signed { xml: out, signing_time })
    }
}

/// Verify a DCC signed by this engine (digests, signature value, signing-certificate digest).
/// For DCCs from other software use a general XMLDSig verifier (xmlsec1, signxml).
pub fn verify(xml: &str) -> Result<(SignerInfo, String), String> {
    let s0 = xml.find("<ds:Signature ").ok_or("no signature found")?;
    let s1 = xml[s0..].find("</ds:Signature>").ok_or("broken signature")? + s0 + "</ds:Signature>".len();
    let start = xml.find(ROOT_OPEN).ok_or("not a DCC")?;
    let unsigned = format!("{}{}", &xml[start..s0], &xml[s1..]);
    let close = unsigned.rfind(ROOT_CLOSE).ok_or("not a DCC")?;
    let root = &unsigned[..close + ROOT_CLOSE.len()];
    let sig = &xml[s0..s1];
    let between = |a: &str, b: &str| -> Result<&str, String> {
        let i = sig.find(a).ok_or(format!("missing {a}"))? + a.len();
        let j = sig[i..].find(b).ok_or(format!("missing {b}"))? + i;
        Ok(&sig[i..j])
    };
    let si_start = sig.find("<ds:SignedInfo").ok_or("missing SignedInfo")?;
    let si_end = sig.find("</ds:SignedInfo>").ok_or("missing SignedInfo")? + "</ds:SignedInfo>".len();
    let si = &sig[si_start..si_end];
    let sp_start = sig.find("<xades:SignedProperties").ok_or("missing SignedProperties")?;
    let sp_end = sig.find("</xades:SignedProperties>").ok_or("missing SignedProperties")? + "</xades:SignedProperties>".len();
    let sp = &sig[sp_start..sp_end];

    let digests: Vec<&str> = si.split("<ds:DigestValue>").skip(1).map(|p| p.split("</ds:DigestValue>").next().unwrap_or("")).collect();
    if digests.len() != 2 {
        return Err("unexpected SignedInfo layout (not signed by dcc-builder?)".into());
    }
    if digests[0] != b64sha(root.as_bytes()) {
        return Err("DOCUMENT CHANGED: the certificate content does not match the signature".into());
    }
    if digests[1] != b64sha(sp.as_bytes()) {
        return Err("SIGNED PROPERTIES CHANGED: signing time or signer data was altered".into());
    }
    let cert_der = B64
        .decode(between("<ds:X509Certificate>", "</ds:X509Certificate>")?.replace(['\n', '\r', ' '], ""))
        .map_err(|_| "bad certificate encoding")?;
    let cert = Certificate::from_der(&cert_der).map_err(|e| format!("embedded certificate: {e}"))?;
    let cert_digest_in_sp = sp.split("<ds:DigestValue xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\">").nth(1)
        .and_then(|p| p.split("</ds:DigestValue>").next()).ok_or("missing certificate digest")?;
    if cert_digest_in_sp != b64sha(&cert_der) {
        return Err("embedded certificate is not the signing certificate".into());
    }
    let spki_der = cert.tbs_certificate().subject_public_key_info().to_der().map_err(|e| e.to_string())?;
    let pubkey = <rsa::PublicKey as rsa::pkcs8::DecodePublicKey>::from_public_key_der(&spki_der)
        .map_err(|e| format!("embedded certificate key: {e}"))?;
    let sv_text = {
        let i = sig.find("<ds:SignatureValue").ok_or("missing SignatureValue")?;
        let j = sig[i..].find('>').ok_or("bad SignatureValue")? + i + 1;
        let k = sig[j..].find("</ds:SignatureValue>").ok_or("bad SignatureValue")? + j;
        &sig[j..k]
    };
    let sv = B64.decode(sv_text.replace(['\n', '\r', ' '], "")).map_err(|_| "bad signature encoding")?;
    pubkey
        .pkcs1v15_verify::<Sha256>(si.as_bytes(), &sv)
        .map_err(|_| "SIGNATURE INVALID: signature value does not match".to_string())?;
    let time = between("<xades:SigningTime>", "</xades:SigningTime>")?.to_string();
    Ok((cert_info(&cert), time))
}
