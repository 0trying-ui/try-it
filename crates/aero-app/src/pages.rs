//! Aero's own pages for when a page can't be shown: offline, site unreachable, page crashed,
//! untrusted certificate. Each says what happened and offers the one next step.
//! Buttons send `"<token>:<action>"` through the page bridge; the token is secret per run, so
//! a web page can't press them.
#![cfg_attr(not(windows), allow(dead_code))]

use aero_core::address::display_parts;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Problem {
    Offline,
    CantReach,
    Crashed,
    Unsafe,
}

pub fn html(problem: Problem, url: &str, token: &str) -> String {
    let site = escape(&display_parts(url).0);
    let (title, text, primary, secondary) = match problem {
        Problem::Offline => (
            "You're offline".to_owned(),
            "Aero can't reach the internet. Check your Wi-Fi or cable, then try again.".to_owned(),
            ("retry", "Try again"),
            None,
        ),
        Problem::CantReach => (
            format!("{site} isn't answering"),
            "The address may be mistyped, or the site may be down for now.".to_owned(),
            ("retry", "Try again"),
            None,
        ),
        Problem::Crashed => (
            "This page stopped working".to_owned(),
            format!("Something on {site} made the page stop. Your other tabs are fine."),
            ("retry", "Reload page"),
            None,
        ),
        Problem::Unsafe => (
            "This site may not be safe".to_owned(),
            format!(
                "{site} sent a security certificate Aero can't trust. Someone could read or change what \
                 you send to it, like passwords. If you didn't expect this, go back."
            ),
            ("back", "Go back"),
            Some(("proceed", "Continue to the site anyway")),
        ),
    };
    let address = escape(url);
    let secondary = secondary
        .map(|(action, label)| format!(r#"<button class="quiet" data-a="{action}">{label}</button>"#))
        .unwrap_or_default();
    format!(
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>{title}</title>
<meta name="color-scheme" content="light dark"><style>
:root{{--bg:#fafafa;--text:#1a1b1f;--dim:#5f6068;--line:#e2e2e6;--accent:#b4501e}}
@media (prefers-color-scheme:dark){{:root{{--bg:#141518;--text:#f4f4f5;--dim:#9a9aa3;--line:#2c2d33}}}}
*{{box-sizing:border-box}}
html,body{{height:100%;margin:0}}
body{{background:var(--bg);color:var(--text);font:15px/1.55 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif;display:flex;align-items:center;justify-content:center;padding:32px}}
main{{max-width:440px;width:100%}}
h1{{font:600 22px/1.3 "Segoe UI Variable Display","Segoe UI",system-ui,sans-serif;margin:0 0 10px}}
p{{margin:0 0 6px;color:var(--dim)}}
.url{{font-size:13px;overflow-wrap:anywhere;margin-bottom:28px}}
.row{{display:flex;gap:16px;align-items:center;flex-wrap:wrap}}
button{{font:inherit;font-weight:600;cursor:pointer;border-radius:8px;padding:9px 18px;border:0;background:var(--accent);color:#fff}}
button.quiet{{background:none;color:var(--dim);font-weight:400;padding:9px 0;text-decoration:underline;text-underline-offset:3px}}
button:hover{{filter:brightness(1.08)}} button.quiet:hover{{color:var(--text);filter:none}}
button:focus-visible{{outline:2px solid var(--text);outline-offset:3px}}
</style></head><body><main>
<h1>{title}</h1><p>{text}</p><p class="url">{address}</p>
<div class="row"><button data-a="{primary_action}" autofocus>{primary_label}</button>{secondary}</div>
</main><script>
document.querySelectorAll('button').forEach(b => b.onclick = () =>
  dispatchEvent(new CustomEvent('aero', {{ detail: '{token}:' + b.dataset.a }})));
</script></body></html>"#,
        primary_action = primary.0,
        primary_label = primary.1,
    )
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_escapes_the_address_and_carries_the_token() {
        let page = html(Problem::CantReach, "https://evil.example/<script>alert(1)</script>", "t0k");
        assert!(!page.contains("<script>alert"));
        assert!(page.contains("&lt;script&gt;"));
        assert!(page.contains("'t0k:'"));
        assert!(html(Problem::Unsafe, "https://x.example", "t").contains(r#"data-a="proceed""#));
    }
}
