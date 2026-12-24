fn field<'a>(data: &mut &'a [u8]) -> Option<&'a [u8]> {
    let (size, rest) = data.split_at_checked(4)?;
    let (value, tail) = rest.split_at_checked(u32::from_le_bytes(size.try_into().ok()?) as usize)?;
    *data = tail;
    Some(value)
}
pub fn files(mut data: &[u8]) -> impl Iterator<Item = (&str, &[u8])> {
    std::iter::from_fn(move || {
        Some((
            std::str::from_utf8(field(&mut data)?).ok()?,
            field(&mut data)?,
        ))
    })
}
pub fn address(name: &str) -> Option<String> {
    use std::fmt::Write;
    let mut url = String::from("/");
    for b in name.strip_suffix(".md")?.bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            url.push(b as char)
        } else {
            write!(url, "%{b:02X}").unwrap();
        }
    }
    url.push('/');
    Some(url)
}
