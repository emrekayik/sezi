//! Find videos from the accessible page, never from guessed screen coordinates.
use super::*;
use core_foundation::url::CFURL;
use std::collections::BTreeMap;
use url::Url;

const MAX_SCROLLS: usize = 8;
const MAX_NODES: usize = 1500;

fn youtube_url(text: &str) -> Option<Url> {
    let url = Url::parse(text).ok()?;
    (url.scheme() == "https"
        && matches!(
            url.host_str(),
            Some("www.youtube.com" | "youtube.com" | "m.youtube.com")
        )
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none())
    .then_some(url)
}

pub(super) enum Mode<'a> {
    Find(&'a str),
    Random,
    Number(u8),
    Results(&'a str),
}

fn results_url(query: &str) -> Url {
    let mut url = Url::parse("https://www.youtube.com/results").unwrap();
    url.query_pairs_mut().append_pair("search_query", query);
    url
}

// Only accept a single matching query on a verified YouTube origin.
fn matches_results(url: &Url, query: &str) -> bool {
    url.path() == "/results"
        && url
            .query_pairs()
            .filter(|(k, _)| k == "search_query")
            .map(|(_, v)| v)
            .eq([query])
}

pub(super) fn open_results(pid: Option<i32>, query: &str) -> Result<String, String> {
    check_stop()?;
    let app = application(None)?;
    if pid.is_some_and(|expected| app.pid().ok() != Some(expected)) {
        return Err("Target application changed.".into());
    }
    let url = results_url(query);
    check_stop()?;
    let status = std::process::Command::new("/usr/bin/open")
        .arg(url.as_str())
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("Cannot open YouTube in the default browser.".into());
    }
    // Opening a URL may switch applications. Bind to the foreground window
    // only once the browser exposes the exact results page.
    let deadline = Instant::now() + Duration::from_secs(12);
    while Instant::now() < deadline {
        pause(250)?;
        if let Ok(target) = Target::current(None)
            && let Ok((_, url)) = target.page()
            && matches_results(&url, query)
        {
            pause(600)?;
            if Instant::now() >= deadline {
                break;
            }
            return target.youtube(Mode::Results(query));
        }
    }
    Err("Cannot verify the requested YouTube results. No click sent.".into())
}

fn video_id(url: &Url) -> Option<String> {
    if url.path() != "/watch" {
        return None;
    }
    let mut ids = url.query_pairs().filter(|(k, _)| k == "v");
    let id = ids.next()?.1;
    (ids.next().is_none()
        && id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)))
    .then(|| id.into_owned())
}

fn url_of(element: &Element) -> Option<Url> {
    let attr = element.attribute("AXURL")?;
    let text = if let Some(url) = attr.downcast::<CFURL>() {
        url.get_string().to_string()
    } else {
        attr.downcast::<CFString>()?.to_string()
    };
    youtube_url(&text)
}

fn ancestor(mut node: Element, role: &str) -> Option<Element> {
    let deadline = Instant::now() + Duration::from_secs(12);
    while Instant::now() < deadline {
        if node.string("AXRole").as_deref() == Some(role) {
            return Some(node);
        }
        node = node.child("AXParent")?;
    }
    None
}

fn inside(p: Point, [x, y, w, h]: [f64; 4]) -> bool {
    p.x >= x && p.x < x + w && p.y >= y && p.y < y + h
}

struct Video {
    point: Point,
    title: String,
    link: Element,
}

impl Target {
    fn page(&self) -> Result<(Element, Url), String> {
        let (p, _) = self.center()?;
        let area = ancestor(self.hit(p)?, "AXWebArea")
            .ok_or("Keep the YouTube page visible in the center of the browser window.")?;
        let url=url_of(&area).ok_or("Cannot verify the active YouTube page. Open youtube.com in a browser that exposes AXURL.")?;
        Ok((area, url))
    }

    fn visible_videos(
        &self,
        area: &Element,
        deadline: Instant,
    ) -> Result<BTreeMap<String, Video>, String> {
        let mut videos = BTreeMap::new();
        let viewport = frame(&self.window).ok_or("No visible window.")?;
        let mut stack = vec![area.clone()];
        for i in 0..MAX_NODES {
            let Some(node) = stack.pop() else { break };
            check_stop()?;
            if Instant::now() >= deadline {
                return Err("Video discovery timed out.".into());
            }
            if i % 50 == 0 {
                self.guard()?;
            }
            let Some(role) = node.string("AXRole") else {
                continue;
            };
            if role == "AXLink" {
                let Some(id) = url_of(&node).and_then(|url| video_id(&url)) else {
                    continue;
                };
                let Some([x, y, w, h]) = frame(&node) else {
                    continue;
                };
                let point = Point {
                    x: x + w / 2.,
                    y: y + h / 2.,
                };
                if w < 4. || h < 4. || !inside(point, viewport) {
                    continue;
                }
                let Ok(hit) = self.hit(point) else { continue };
                if ancestor(hit, "AXLink").as_ref() != Some(&node) {
                    continue;
                }
                let title = ["AXTitle", "AXDescription"]
                    .iter()
                    .filter_map(|k| node.string(k))
                    .find(|s| !s.trim().is_empty())
                    .unwrap_or_default();
                if videos
                    .get(&id)
                    .is_none_or(|existing: &Video| existing.title.len() < title.len())
                {
                    videos.insert(
                        id,
                        Video {
                            point,
                            title,
                            link: node,
                        },
                    );
                }
                continue;
            }
            if matches!(role.as_str(),"AXStaticText"|"AXImage"|"AXButton"|"AXTextField"|"AXTextArea"|"AXWebArea" if node!=*area)
            {
                continue;
            }
            let remaining = MAX_NODES.saturating_sub(i + 1 + stack.len());
            if remaining > 0 {
                stack.extend(node.children(remaining.min(200)).into_iter().rev());
            }
        }
        self.guard()?;
        Ok(videos)
    }

    pub(super) fn youtube(&self, mode: Mode<'_>) -> Result<String, String> {
        let deadline = Instant::now() + Duration::from_secs(30);
        let (area, page) = self.page()?;
        if let Mode::Results(query) = mode
            && !matches_results(&page, query)
        {
            return Err("Search results changed. No click sent.".into());
        }
        let scan = || {
            let videos = self.visible_videos(&area, deadline)?;
            let (live, url) = self.page()?;
            if live != area || url != page {
                return Err("YouTube page changed. Stopping.".to_string());
            }
            if Instant::now() >= deadline {
                return Err("Video discovery timed out.".into());
            }
            Ok(videos)
        };
        if let Mode::Find(query) = mode {
            let query = normalized(query);
            return search(
                || {
                    let videos = scan()?;
                    Ok(videos
                        .iter()
                        .find(|(_, v)| normalized(&v.title).contains(&query))
                        .map(|(id, v)| {
                            format!("Found {} — https://www.youtube.com/watch?v={id}", v.title)
                        }))
                },
                || {
                    let (point, h) = self.center()?;
                    self.wheel(Direction::Down, point, h)?;
                    pause(750)
                },
            );
        }
        let mut videos = scan()?;
        if matches!(mode, Mode::Results(_)) {
            for _ in 0..6 {
                if !videos.is_empty() {
                    break;
                }
                pause(500)?;
                videos = scan()?;
            }
        }
        if let Some(current) = video_id(&page) {
            videos.remove(&current);
        }
        if videos.is_empty() {
            return Err("No visible YouTube watch links found.".into());
        }
        unsafe extern "C" {
            fn arc4random_uniform(upper: u32) -> u32;
        }
        let mut videos = videos.into_iter().collect::<Vec<_>>();
        let index = if let Mode::Number(position) = mode {
            videos.sort_by(|(_, a), (_, b)| {
                a.point
                    .y
                    .total_cmp(&b.point.y)
                    .then(a.point.x.total_cmp(&b.point.x))
            });
            usize::from(position) - 1
        } else {
            // SAFETY: Candidate count is nonzero and bounded by MAX_NODES.
            unsafe { arc4random_uniform(videos.len() as u32) as usize }
        };
        let (id, video) = videos
            .into_iter()
            .nth(index)
            .ok_or("Not enough visible YouTube videos.")?;
        self.guard()?;
        mouse(5, video.point, false, 0)?;
        pause(120)?;
        let (live, url) = self.page()?;
        if live != area || url != page {
            return Err("Page changed before click.".into());
        }
        let hit = ancestor(self.hit(video.point)?, "AXLink");
        if hit.as_ref() != Some(&video.link)
            || url_of(&video.link).and_then(|v| video_id(&v)).as_ref() != Some(&id)
        {
            return Err("Video moved or changed. No click sent.".into());
        }
        check_stop()?;
        crate::menu::highlight([video.point.x as i32 - 10, video.point.y as i32 - 10, 20, 20]);
        mouse(1, video.point, false, 1)?;
        mouse(2, video.point, false, 1)?;
        for _ in 0..10 {
            pause(350)?;
            self.guard()?;
            if self.page().ok().and_then(|(_, u)| video_id(&u)).as_ref() == Some(&id) {
                return Ok(format!(
                    "Opened YouTube video {id}. Playback depends on browser settings."
                ));
            }
        }
        Err("Click sent but navigation could not be verified. No second click sent.".into())
    }
}

fn search(
    mut scan: impl FnMut() -> Result<Option<String>, String>,
    mut scroll: impl FnMut() -> Result<(), String>,
) -> Result<String, String> {
    for step in 0..=MAX_SCROLLS {
        if let Some(found) = scan()? {
            return Ok(found);
        }
        if step < MAX_SCROLLS {
            scroll()?;
        }
    }
    Err("No matching visible video title after eight scrolls.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_search_stops_on_match_limit_or_cancellation() {
        let mut steps = 0;
        let mut pages = [None, None, Some("Rust".to_owned())].into_iter();
        assert_eq!(
            search(
                || Ok(pages.next().unwrap()),
                || {
                    steps += 1;
                    Ok(())
                }
            )
            .unwrap(),
            "Rust"
        );
        assert_eq!(steps, 2);
        steps = 0;
        assert!(
            search(
                || Ok(None),
                || {
                    steps += 1;
                    Ok(())
                }
            )
            .is_err()
        );
        assert_eq!(steps, MAX_SCROLLS);
        assert!(search(|| Err("cancelled".into()), || panic!("unexpected scroll")).is_err());
        assert!(search(|| Ok(None), || Err("focus changed".into())).is_err());
    }

    #[test]
    fn search_is_bound_to_one_encoded_query() {
        let query = "C++ & Rust #1 / 音楽?search_query=other";
        let url = results_url(query);
        assert_eq!(
            url.origin().ascii_serialization(),
            "https://www.youtube.com"
        );
        assert_eq!(url.query_pairs().count(), 1);
        assert!(matches_results(&url, query));
        assert!(!matches_results(&url, "Rust"));
        for path in [
            "/watch?search_query=Rust",
            "/results",
            "/results?search_query=Rust&search_query=other",
        ] {
            assert!(!matches_results(&url.join(path).unwrap(), "Rust"));
        }
        let valid = url
            .join("/results?search_query=Rust%20tutorials&hl=en")
            .unwrap();
        assert!(matches_results(&valid, "Rust tutorials"));
    }

    #[test]
    fn only_direct_watch_links_qualify() {
        let id = |s: &str| youtube_url(s).and_then(|u| video_id(&u));
        assert_eq!(
            id("https://www.youtube.com/watch?v=AbC_9-XYZ01&t=3").as_deref(),
            Some("AbC_9-XYZ01")
        );
        for url in [
            "https://youtube.com.example.org/watch?v=AbC_9-XYZ01",
            "https://youtube.com/redirect?v=AbC_9-XYZ01",
            "https://youtube.com/watch?v=bad",
            "https://youtube.com/watch?v=AbC_9-XYZ01&v=12345678901",
            "https://youtube.com/shorts/12345678901",
            "http://youtube.com/watch?v=AbC_9-XYZ01",
        ] {
            assert!(id(url).is_none());
        }
    }
}
