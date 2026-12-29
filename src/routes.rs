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
pub fn is_photo(name: &str) -> bool {
    name.ends_with(".png") || name.ends_with(".jpg") || name.ends_with(".jpeg")
}
pub fn address(name: &str) -> Option<String> {
    Some(url(name.strip_suffix(".md")?))
}
pub fn url(name: &str) -> String {
    use std::fmt::Write;
    let mut url = String::from("/");
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            url.push(b as char)
        } else {
            write!(url, "%{b:02X}").unwrap();
        }
    }
    url.push('/');
    url
}

pub fn date(value: &str) -> String {
    let s = value.trim().replace('.', "-");
    let parts = s.split('-').collect::<Vec<_>>();
    if !(2..=3).contains(&parts.len())
        || parts[0].len() != 4
        || !parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit()))
    {
        return String::new();
    }
    let month = parts[1].parse::<usize>().unwrap_or(0);
    if !(1..=12).contains(&month) {
        return String::new();
    }
    let mut result = format!("{}-{month:02}", parts[0]);
    if let Some(day) = parts.get(2) {
        let y = parts[0].parse::<u32>().unwrap();
        let feb = if y.is_multiple_of(400) || y.is_multiple_of(4) && !y.is_multiple_of(100) {
            29
        } else {
            28
        };
        let max = [31, feb, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1];
        let d = day.parse::<usize>().unwrap_or(0);
        if !(1..=max).contains(&d) {
            return String::new();
        }
        result.push_str(&format!("-{d:02}"));
    }
    result
}

pub fn collection(path: &str) -> String {
    url(path.rsplit_once('.').map_or(path, |(stem, _)| stem))
}
pub fn photo(path: &str, file: &str) -> String {
    format!(
        "{}{}",
        collection(path),
        url(file.trim_start_matches('@')).trim_start_matches('/')
    )
}
pub fn project(title: &str, index: usize) -> String {
    let stem = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_lowercase();
    let suffix = if index == 0 {
        String::new()
    } else {
        format!("-{}", index + 1)
    };
    url(&format!(
        "projects/{}{suffix}",
        if stem.is_empty() { "item" } else { &stem }
    ))
}
