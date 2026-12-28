use super::*;
pub fn icon<'a>(key: &str, size: f32, color: Color) -> E<'a> {
    let path = match key {
        "home" => "M3 10 12 3l9 7v10a1 1 0 0 1-1 1h-5v-8H9v8H4a1 1 0 0 1-1-1Z",
        "servers" => {
            "M5 3h14q2 0 2 2v3q0 2-2 2H5q-2 0-2-2V5q0-2 2-2Zm0 11h14q2 0 2 2v3q0 2-2 2H5q-2 0-2-2v-3q0-2 2-2ZM7 6.5h1M7 17.5h1"
        }
        "apps" => {
            "M4 3h5q1 0 1 1v5q0 1-1 1H4q-1 0-1-1V4q0-1 1-1Zm11 0h5q1 0 1 1v5q0 1-1 1h-5q-1 0-1-1V4q0-1 1-1ZM4 14h5q1 0 1 1v5q0 1-1 1H4q-1 0-1-1v-5q0-1 1-1Zm11 0h5q1 0 1 1v5q0 1-1 1h-5q-1 0-1-1v-5q0-1 1-1Z"
        }
        "logs" => "M6 3h12q2 0 2 2v14q0 2-2 2H6q-2 0-2-2V5q0-2 2-2Zm2 5h8m-8 4h8m-8 4h5",
        "settings" => {
            "M9.6 3 10 2h4l.6 2.4 2.3 1.3 2.4-.7 2 3.5-1.8 1.8v3.4l1.8 1.8-2 3.5-2.4-.7-2.3 1.3L14 22h-4l-.6-2.4-2.3-1.3-2.4.7-2-3.5 1.8-1.8v-3.4L2.7 8.5l2-3.5 2.4.7 2.3-1.3ZM15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 1 1 7 0"
        }
        "power" => "M12 2.7v9.2M6.45 5.85a8.6 8.6 0 1 0 11.1 0",
        "clock" => "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3 2",
        "sync" => "M3 11a9 9 0 0 1 15-6l2 2M20 3v5h-5m6 5a9 9 0 0 1-15 6l-2-2m0 4v-5h5",
        "route" => {
            "M4 5h6m4 0h6M4 12h2m4 0h10M4 19h10m4 0h2M14 5a2 2 0 1 1-4 0 2 2 0 1 1 4 0m-4 7a2 2 0 1 1-4 0 2 2 0 1 1 4 0m8 7a2 2 0 1 1-4 0 2 2 0 1 1 4 0"
        }
        "chevron" => "M9 5l7 7-7 7",
        "expand" => "M6 9l6 6 6-6",
        "down" => "M12 4v16m-6-6 6 6 6-6",
        "up" => "M12 20V4m-6 6 6-6 6 6",
        "ping" => "M3 13h4l3-9 4 16 3-10 2 3h3",
        "globe" => {
            "M21.5 12a9.5 9.5 0 1 1-19 0 9.5 9.5 0 1 1 19 0M3 12h18M12 2.5c-5.3 5.2-5.3 13.8 0 19 5.3-5.2 5.3-13.8 0-19"
        }
        "auto" => "M14 2 4 14h7l-1 8 10-12h-7z",
        "check" => "m4 12 5 5L20 6",
        "add" => "M12 5v14M5 12h14",
        "hide" => "M5 5l14 14M19 5 5 19",
        "minimize" => "M4 12h16",
        "maximize" => "M5 5h14v14H5Z",
        "search" => "M18 10.5A7.5 7.5 0 1 1 3 10.5a7.5 7.5 0 1 1 15 0Zm-2 5.5 5 5",
        "link" => {
            "M10 14a5 5 0 0 0 7 0l3-3a5 5 0 0 0-7-7l-2 2m3 4a5 5 0 0 0-7 0l-3 3a5 5 0 0 0 7 7l2-2"
        }
        "warn" => "M12 8v5m0 3v.3M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0",
        "trash" => "M3 6h18M9 6V3h6v3m-9 0 1 15h10l1-15M10 10v7m4-7v7",
        "save" => "M12 2v13m-5-5 5 5 5-5M4 15v5h16v-5",
        "window" => "M3 5h18v14H3ZM3 9h18",
        "core" => "M5 5h14v14H5ZM9 9h6v6H9ZM9 2v3m6-3v3M9 19v3m6-3v3M2 9h3m-3 6h3m14-6h3m-3 6h3",
        _ => "M12 12h1",
    };
    let [r, g, b, _] = color.into_rgba8();
    let raw = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="rgb({r},{g},{b})" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="{path}"/></svg>"#
    );
    svg(svg::Handle::from_memory(raw.into_bytes()))
        .width(size)
        .height(size)
        .into()
}
