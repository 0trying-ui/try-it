//! Browser extensions: the ones you added, and reading the packages the Chrome Web Store hands out.

#[derive(Clone, Debug, PartialEq)]
pub struct Extension {
    /// 32 letters a–p, made from the maker's key.
    pub id: String,
    pub on: bool,
    /// The extension's own page ("popup.html"), or empty.
    pub page: String,
    pub name: String,
}

fn is_id(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

/// The extension a Chrome Web Store page is about.
pub fn store_id(url: &str) -> Option<&str> {
    let path = url.strip_prefix("https://chromewebstore.google.com/detail/")?;
    path.split(['?', '#']).next()?.split('/').find(|part| is_id(part))
}

pub fn to_text(list: &[Extension]) -> String {
    let clean = |s: &str| s.replace(['\t', '\r', '\n'], " ");
    list.iter().map(|e| format!("{}\t{}\t{}\t{}\n", e.id, e.on, clean(&e.page), clean(&e.name))).collect()
}

pub fn from_text(text: &str) -> Vec<Extension> {
    let line = |l: &str| {
        let mut parts = l.splitn(4, '\t').map(str::to_owned);
        let (id, on, page, name) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
        is_id(&id).then(|| Extension { id, on: on == "true", page, name })
    };
    text.lines().filter_map(line).collect()
}

/// The id that belongs to a key, from the key's SHA-256.
pub fn id_of(sha256: &[u8; 32]) -> String {
    sha256[..16].iter().flat_map(|b| [b >> 4, b & 15]).map(|n| (b'a' + n) as char).collect()
}

/// Splits a .crx package (version 3) into the keys that signed it and the zip inside.
pub fn open_crx(bytes: &[u8]) -> Option<(Vec<&[u8]>, &[u8])> {
    let number = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    if !bytes.starts_with(b"Cr24") || number(4)? != 3 {
        return None;
    }
    let end = 12usize.checked_add(number(8)? as usize)?;
    let header = bytes.get(12..end)?;
    let mut keys = Vec::new();
    // Fields 2 and 3 are the signatures (RSA, ECDSA); field 1 in each is its key.
    for (_, proof) in fields(header)?.into_iter().filter(|f| f.0 == 2 || f.0 == 3) {
        keys.extend(fields(proof)?.into_iter().filter(|f| f.0 == 1).map(|f| f.1));
    }
    Some((keys, &bytes[end..]))
}

/// The fields of a protobuf message made only of byte strings, as a .crx header is.
pub fn fields(mut b: &[u8]) -> Option<Vec<(u64, &[u8])>> {
    fn varint(b: &mut &[u8]) -> Option<u64> {
        let mut n = 0;
        for shift in (0..63).step_by(7) {
            let (&first, rest) = b.split_first()?;
            *b = rest;
            n |= u64::from(first & 127) << shift;
            if first < 128 {
                return Some(n);
            }
        }
        None
    }
    let mut out = Vec::new();
    while !b.is_empty() {
        let tag = varint(&mut b)?;
        let len = usize::try_from(varint(&mut b)?).ok()?;
        if tag & 7 != 2 || len > b.len() {
            return None;
        }
        let (value, rest) = b.split_at(len);
        out.push((tag >> 3, value));
        b = rest;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "ddkjiahejlhfcafbddmgiahcphecmpfh";

    #[test]
    fn only_store_pages_offer_an_extension() {
        let page = format!("https://chromewebstore.google.com/detail/some-name/{ID}?hl=en");
        assert_eq!(store_id(&page), Some(ID));
        assert_eq!(store_id(&format!("https://chromewebstore.google.com/detail/{ID}")), Some(ID));
        assert_eq!(store_id("https://chromewebstore.google.com/detail/some-name/short"), None);
        assert_eq!(store_id(&format!("https://chromewebstore.google.com.evil.com/detail/x/{ID}")), None);
        assert_eq!(store_id(&format!("https://evil.com/https://chromewebstore.google.com/detail/x/{ID}")), None);
    }

    #[test]
    fn the_list_comes_back() {
        let e = Extension { id: ID.into(), on: true, page: "popup.html".into(), name: "A\tB\nC".into() };
        assert_eq!(from_text(&to_text(&[e.clone()])), [Extension { name: "A B C".into(), ..e }]);
        assert!(from_text("..\\..\\x\ttrue\t\tBad\njunk").is_empty());
    }

    #[test]
    fn packages_open_and_broken_ones_dont() {
        let field = |n: u8, v: &[u8]| [&[n << 3 | 2, v.len() as u8][..], v].concat();
        let header = [field(2, &[field(1, b"KEY"), field(2, b"sig")].concat()), field(3, &field(1, b"KEY2"))].concat();
        let crx = [b"Cr24".as_slice(), &3u32.to_le_bytes(), &(header.len() as u32).to_le_bytes(), &header, b"PKzip"].concat();
        assert_eq!(open_crx(&crx), Some((vec![b"KEY".as_slice(), b"KEY2"], b"PKzip".as_slice())));
        for cut in 0..12 + header.len() {
            assert_eq!(open_crx(&crx[..cut]), None, "{cut}");
        }
        assert_eq!(open_crx(b"Cr24\x03\0\0\0\xff\xff\xff\xff"), None);
        let mut sha = [0; 32];
        sha[..2].copy_from_slice(&[0x3a, 0xf0]);
        assert_eq!(id_of(&sha), format!("dkpa{}", "a".repeat(28)));
    }
}
