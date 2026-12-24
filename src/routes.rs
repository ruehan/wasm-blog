pub const POSTS: [&str; 3] = ["/posts/ridges/", "/posts/walk/", "/posts/windows/"];
pub fn index(path: &str) -> Option<usize> {
    if path == "/" {
        Some(0)
    } else {
        POSTS.iter().position(|p| *p == path)
    }
}
