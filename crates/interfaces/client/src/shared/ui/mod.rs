use dioxus::prelude::*;

#[cfg(test)]
mod tests;

/// 控制台和 Chat 首页共用的线性图标名称。
///
/// # Examples
///
/// ```ignore
/// rsx! { Icon { name: IconName::Send, size: 14 } }
/// ```
///
/// # Notes
///
/// 图标使用内联 SVG 路径渲染，不引入额外的图标依赖；新增名称应优先复用
/// 现有线性视觉风格。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IconName {
    AlertCircle,
    AlertTriangle,
    ArrowRight,
    /// Chat 助手头像图标。
    Bot,
    Bell,
    Building,
    Chart,
    Check,
    CheckCircle,
    ChevronDown,
    Code2,
    Copy,
    Coins,
    Cpu,
    CreditCard,
    Dollar,
    DollarSign,
    Download,
    Gauge,
    Globe,
    Key,
    Layers,
    Layout,
    Menu,
    /// 侧边栏布局图标。
    PanelLeft,
    /// 带折叠提示的侧边栏布局图标。
    PanelLeftClose,
    Plus,
    /// 消息发送图标。
    Send,
    /// 推理参数设置图标。
    Settings2,
    /// 横向滑块配置图标。
    SlidersHorizontal,
    /// 停止生成图标。
    Stop,
    /// 删除会话图标。
    Trash2,
    /// 用户头像图标。
    User,
    X,
    Search,
    Receipt,
    RefreshCw,
    RotateCcw,
    Save,
    Server,
    Settings,
    Shield,
    Terminal,
    Store,
    Trending,
    Users,
    Play,
    PowerOff,
    Workflow,
    Zap,
}

impl IconName {
    const fn path(self) -> &'static str {
        match self {
            Self::AlertCircle => "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0ZM12 8v4M12 16h.01",
            Self::AlertTriangle => "m21.73 18-8-14a2 2 0 0 0-3.46 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3ZM12 9v4M12 17h.01",
            Self::ArrowRight => "M5 12h14m-7-7 7 7-7 7",
            Self::Bot => "M12 8V4H8m4 4h4m-4 0H8m-4 4a4 4 0 0 1 4-4h8a4 4 0 0 1 4 4v5a3 3 0 0 1-3 3H7a3 3 0 0 1-3-3v-5Zm4 1h.01M16 13h.01M9 17h6",
            Self::Bell => "M10.268 21a2 2 0 0 0 3.464 0M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326",
            Self::Building => "M3 21h18M6 21V3h12v18M9 7h1M9 11h1M9 15h1M14 7h1M14 11h1M14 15h1",
            Self::Chart => "M3 3v16a2 2 0 0 0 2 2h16m-2-12-5 5-4-4-3 3",
            Self::Check => "M20 6 9 17l-5-5",
            Self::CheckCircle => "M22 11.08V12a10 10 0 1 1-5.93-9.14M9 11l3 3L22 4",
            Self::ChevronDown => "m6 9 6 6 6-6",
            Self::Code2 => "m18 16 4-4-4-4M6 8l-4 4 4 4m8.5-12-5 16",
            Self::Copy => "M8 8h12v12H8zM4 16H3a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1h12a1 1 0 0 1 1 1v1",
            Self::Coins => "M8 14a6 6 0 1 0 0-12 6 6 0 0 0 0 12Zm10.09-3.63A6 6 0 1 1 10.34 18M7 6h1v4m8.71 3.88.7.71-2.82 2.82",
            Self::Cpu => "M4 4h16v16H4zM9 1v3m6-3v3m-6 16v3m6-3v3m5-14h3m-3 5h3M1 9h3m-3 5h3M9 9h6v6H9z",
            Self::CreditCard => "M4 5h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2Zm-2 5h20",
            Self::Dollar => "M12 2v20m5-16H9.5a3.5 3.5 0 0 0 0 7h5a3.5 3.5 0 0 1 0 7H6",
            Self::DollarSign => "M12 2v20m5-16.5A5 5 0 0 0 12 4a5 5 0 0 0 0 10 5 5 0 0 1 0 10 5 5 0 0 1-5-1.5",
            Self::Download => "M12 15V3M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4m4-5 5 5 5-5",
            Self::Gauge => "m12 14 4-4M3.34 19a10 10 0 1 1 17.32 0",
            Self::Globe => "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20ZM2 12h20M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10",
            Self::Key => "m15.5 7.5 2.3 2.3a1 1 0 0 0 1.4 0l2.1-2.1a1 1 0 0 0 0-1.4L19 4",
            Self::Layers => "m12.83 2.18 8 4a2 2 0 0 1 0 3.58l-8 4a2 2 0 0 1-1.79 0l-8-4a2 2 0 0 1 0-3.58l8-4a2 2 0 0 1 1.79 0Zm9.17 10.32-9.17 4.59a2 2 0 0 1-1.79 0L2 12.5m20 5-9.17 4.59a2 2 0 0 1-1.79 0L2 17.5",
            Self::Layout => "M4 3h5a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1ZM15 3h5a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-5a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1ZM15 12h5a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1h-5a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1ZM4 16h5a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1Z",
            Self::Menu => "M4 6h16M4 12h16M4 18h16",
            Self::PanelLeft => "M4 3h16a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1ZM8 3v18",
            Self::PanelLeftClose => "M4 3h16a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1ZM9 3v18M16 15l-3-3 3-3",
            Self::Plus => "M12 5v14M5 12h14",
            Self::Send => "m22 2-7 20-4-9-9-4 20-7Z",
            Self::Settings2 => "M14 17H5M19 7h-9m7 10a3 3 0 1 0 0-6 3 3 0 0 0 0 6ZM7 10a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z",
            Self::SlidersHorizontal => "M21 4h-7M10 4H3m18 8h-9M8 12H3m18 8h-5m-4 0H3M14 1v6M8 9v6M16 17v6",
            Self::Stop => "M6 6h12v12H6z",
            Self::Trash2 => "M10 11v6M14 11v6M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6M3 6h18M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2",
            Self::User => "M20 21a8 8 0 0 0-16 0M12 13a4 4 0 1 0 0-8 4 4 0 0 0 0 8Z",
            Self::X => "M18 6 6 18M6 6l12 12",
            Self::Search => "m21 21-4.3-4.3M11 19a8 8 0 1 1 0-16 8 8 0 0 1 0 16",
            Self::Receipt => "M15 12h-5m5-4h-5m9 9V5a2 2 0 0 0-2-2H4M8 21h12a2 2 0 0 0 2-2v-1a1 1 0 0 0-1-1H11a1 1 0 0 0-1 1v1a2 2 0 1 1-4 0V5a2 2 0 1 0-4 0v2a1 1 0 0 0 1 1h3",
            Self::RefreshCw => "M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8m0-5v5h-5M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16m5 0H3v5",
            Self::RotateCcw => "M3 12a9 9 0 1 0 3-6.7M3 4v5h5",
            Self::Save => "M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2ZM17 21v-8H7v8M7 3v5h8",
            Self::Server => "M4 2h16a2 2 0 0 1 2 2v4a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2Zm0 12h16a2 2 0 0 1 2 2v4a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2v-4a2 2 0 0 1 2-2ZM6 6h.01m0 12h.01",
            Self::Settings => "M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.38a2 2 0 0 0-.73-2.73l-.15-.09a2 2 0 0 1-1-1.74v-.51a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6Z",
            Self::Shield => "M20 13c0 5-3.5 7.5-8 9-4.5-1.5-8-4-8-9V5l8-3 8 3zM9 12l2 2 4-4",
            Self::Terminal => "M12 19h8m-16-2 6-6-6-6",
            Self::Store => "M15 21v-5a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v5M17.774 10.31a1.12 1.12 0 0 0-1.549 0 2.5 2.5 0 0 1-3.451 0 1.12 1.12 0 0 0-1.548 0 2.5 2.5 0 0 1-3.452 0 1.12 1.12 0 0 0-1.549 0 2.5 2.5 0 0 1-3.77-3.248l2.889-4.184A2 2 0 0 1 7 2h10a2 2 0 0 1 1.653.873l2.895 4.192a2.5 2.5 0 0 1-3.774 3.244M4 10.95V19a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-8.05",
            Self::Trending => "m22 7-8.5 8.5-5-5L2 17m14-10h6v6",
            Self::Users => "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2m7-10a4 4 0 1 0 0-8 4 4 0 0 0 0 8Zm6 10v-2a4 4 0 0 0-3-3.87m3-11.13a4 4 0 0 1 0 7.75",
            Self::Play => "M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z",
            Self::PowerOff => "M18.36 6.64A9 9 0 0 1 20.77 15M6.16 6.16a9 9 0 1 0 12.68 12.68M12 2v4m-10-4 20 20",
            Self::Workflow => "M3 3h8v8H3zM13 13h8v8h-8zM7 11v3a2 2 0 0 0 2 2h4",
            Self::Zap => "M4 14a1 1 0 0 1-.78-1.63l9-11a.5.5 0 0 1 .87.45l-1.7 6.8A1 1 0 0 0 11.36 9H20a1 1 0 0 1 .78 1.63l-9 11a.5.5 0 0 1-.87-.45l1.7-6.8A1 1 0 0 0 9.94 14Z",
        }
    }
}

#[component]
pub fn Icon(name: IconName, #[props(default = 16)] size: u8) -> Element {
    rsx! {
        svg {
            width: size,
            height: size,
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            role: "presentation",
            if name == IconName::CheckCircle {
                circle { cx: "12", cy: "12", r: "10" }
                path { d: "m9 12 2 2 4-4" }
            } else if name == IconName::Cpu {
                path { d: "M12 20v2" }
                path { d: "M12 2v2" }
                path { d: "M17 20v2" }
                path { d: "M17 2v2" }
                path { d: "M2 12h2" }
                path { d: "M2 17h2" }
                path { d: "M2 7h2" }
                path { d: "M20 12h2" }
                path { d: "M20 17h2" }
                path { d: "M20 7h2" }
                path { d: "M7 20v2" }
                path { d: "M7 2v2" }
                rect { x: "4", y: "4", width: "16", height: "16", rx: "2" }
                rect { x: "8", y: "8", width: "8", height: "8", rx: "1" }
            } else if name == IconName::Key {
                path { d: name.path() }
                path { d: "m21 2-9.6 9.6" }
                circle { cx: "7.5", cy: "15.5", r: "5.5" }
            } else if name == IconName::Globe {
                circle { cx: "12", cy: "12", r: "10" }
                path { d: "M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20" }
                path { d: "M2 12h20" }
            } else {
                path { d: name.path() }
            }
        }
    }
}

#[component]
pub fn Logo(#[props(default = 28)] size: u8) -> Element {
    rsx! {
        svg { width: size, height: size, view_box: "0 0 24 24", fill: "none",
            defs { linearGradient { id: "burnCloudGrad", x1: "0", y1: "0", x2: "0", y2: "1", stop { offset: "0%", stop_color: "#f7b52c" } stop { offset: "100%", stop_color: "#e95513" } } }
            path { d: "M17.8 10.1q-.6-.9-1.4-1.9S14.6 6.1 14.9 3c0 0-6.9 2.7-7 8.2 0 0-1-1.6-.8-4.6 0 0-2.2 2.1-2.5 5.5-2.1.7-3.8 2.5-3.8 4.3 0 2.5 2.7 4.6 5.9 4.6-2.4-.4-4.2-2-4.2-4 0-1.4.8-2.5 2-3.3q.1 1.1.5 2.4s1.2 3.8 5.4 4.8c1.2.3 2.5.2 3.7-.3 1.3-.6 2.8-1.8 2.8-4.5 0 0 .1-2.7-1.5-4.1 0 0 2.1 5-1.8 6.5-1.3.5-2.6.5-3.9 0-1.7-.7-3.8-2.5-3.5-7.2 0 0 1 3.4 3.2 4.7 0 0-2-5.8 3.9-9.8 0 0 .5 2.1 1.9 3.3.4.4 4 3.2 3.3 8 .7-.9 1.3-3.1.7-4.8 0 0-.1-.4-.4-.9 1.5.3 2.7 1.5 2.8 4.2.1 2.3-1.6 4.2-3.8 5 3-.4 5.4-2.7 5.4-5.6 0-2.8-2.2-5.1-5.4-5.3z", fill: "url(#burnCloudGrad)" }
        }
    }
}

#[component]
pub fn Button(
    label: String,
    href: Option<String>,
    #[props(default)] secondary: bool,
    #[props(default)] warning: bool,
    #[props(default)] icon: Option<IconName>,
) -> Element {
    let class = if warning {
        "button button-warning"
    } else if secondary {
        "button button-secondary"
    } else {
        "button button-primary"
    };
    rsx! { Link { role: "button", class: class, to: href.unwrap_or_else(|| "#".to_string()), if let Some(name) = icon { Icon { name, size: 14 } } span { {label} } } }
}

#[component]
pub fn Badge(label: String, #[props(default)] tone: String) -> Element {
    let class = match tone.as_str() {
        "healthy" | "success" => "badge-success",
        "warning" => "badge-warning",
        "error" | "critical" => "badge-error",
        "brand" => "badge-brand",
        "marketplace-accent" => "badge-accent",
        "accent" => "badge-neutral",
        _ => "tier",
    };
    rsx! { span { class: class, {label} } }
}

#[component]
pub fn MetricCard(
    label: String,
    value: String,
    detail: String,
    #[props(default)] unit: Option<String>,
    #[props(default)] trend: Option<String>,
    #[props(default)] trend_positive: bool,
    #[props(default)] status: Option<String>,
    #[props(default)] status_tone: String,
    #[props(default)] badge: Option<String>,
) -> Element {
    let trend_class = if trend_positive {
        "trend trend-positive"
    } else {
        "trend"
    };
    let badge_class = match status_tone.as_str() {
        "warning" => "badge-warning",
        "critical" | "error" => "badge-error",
        "neutral" => "badge-neutral",
        _ => "badge-success",
    };
    rsx! {
        article { class: "metric-card",
            div { class: "metric-label-row",
                span { class: "metric-label", {label} }
                if let Some(badge) = badge { span { class: badge_class, {badge} } }
                if let Some(status) = status {
                    if status_tone == "neutral" {
                        span { class: "status status-neutral", span { class: "status-label", {status} } }
                    } else {
                        span { class: "status", span { class: "status-dot" } span { class: "status-label", {status} } }
                    }
                }
            }
            div { class: "metric-value-row", strong { {value} } if let Some(unit) = unit { span { class: "metric-unit", {unit} } } }
            div { class: "metric-meta",
                if let Some(trend) = trend { span { class: trend_class, {trend} } }
                span { class: "metric-subtitle", {detail} }
            }
        }
    }
}

#[component]
pub fn Card(title: String, children: Element) -> Element {
    rsx! {
        section { class: "panel",
            div { class: "section-header", h2 { {title} } }
            {children}
        }
    }
}

#[component]
pub fn GlobalStyle() -> Element {
    rsx! { style { {STYLE} } }
}

const STYLE: &str = r#"
@import url('https://fonts.googleapis.com/css2?family=Plus+Jakarta+Sans:wght@400;500;600;700;800&family=JetBrains+Mono:wght@400;500;600;700&display=swap');
:root { --sans: "Plus Jakarta Sans", -apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", Roboto, sans-serif; --mono: "JetBrains Mono", "SF Mono", Menlo, Monaco, Consolas, monospace; font-family: var(--sans); color: #111827; background: #f8f9fa; }
* { box-sizing: border-box; border-color: rgba(229,231,235,.8); -webkit-font-smoothing: antialiased; -moz-osx-font-smoothing: grayscale; }
html, body, #main { min-height: 100%; }
html { line-height: 1.5; }
body { margin: 0; overflow-x: hidden; background: #f8f9fa; color: #111827; font-family: var(--sans); line-height: inherit; font-feature-settings: "cv02", "cv03", "cv04", "cv11"; }
a { color: inherit; text-decoration: none; }
button, input, select, textarea { font: inherit; }
button:focus-visible, a:focus-visible, input:focus-visible { outline: 2px solid #111827; outline-offset: 2px; }
::selection { color: #fff; background: #111827; }
::-webkit-scrollbar { width: 6px; height: 6px; }
::-webkit-scrollbar-track { background: transparent; }
::-webkit-scrollbar-thumb { border-radius: 9999px; background: rgba(156,163,175,.35); }
::-webkit-scrollbar-thumb:hover { background: rgba(107,114,128,.6); }
.app-shell { display: flex; width: 100%; height: 100vh; overflow: hidden; background: #f9fafb; color: #111827; font-family: var(--sans); user-select: none; }
.sidebar { position: relative; z-index: 30; display: flex; width: 240px; flex: 0 0 240px; flex-direction: column; border-right: 1px solid #e5e7eb; background: rgba(249,250,251,.95); backdrop-filter: blur(8px); }
.sidebar-brand-area { position: relative; padding: 14px; border-bottom: 1px solid rgba(229,231,235,.8); }
.role-switcher { position: relative; }
.brand-button { display: flex; width: 100%; align-items: center; justify-content: space-between; padding: 10px; border: 1px solid rgba(229,231,235,.9); border-radius: 16px; background: #fff; box-shadow: 0 1px 2px rgba(0,0,0,.02); color: #111827; cursor: pointer; text-align: left; }
.brand-identity { display: flex; min-width: 0; align-items: center; gap: 10px; }
.brand-copy { display: flex; min-width: 0; flex-direction: column; }
.brand-name-row { display: flex; align-items: center; gap: 6px; }
.brand-copy strong { display: block; font-size: 13px; font-weight: 800; line-height: 1.5; letter-spacing: -.025em; }
.brand-role-row { display: flex; max-width: none; min-width: 0; align-items: center; gap: 4px; overflow: hidden; color: #6b7280; font: 600 10px/15px var(--mono); white-space: nowrap; }
.brand-role-row > span { flex: 0 0 auto; min-width: 0; overflow: visible; text-overflow: clip; }
.brand-role-row small { min-width: 0; flex: 1 1 auto; overflow: hidden; color: #9ca3af; font: 600 9px/1.5 var(--mono); text-overflow: ellipsis; }
.role-color-dot { display: inline-block; width: 6px; height: 6px; border-radius: 50%; background: #10b981; box-shadow: 0 0 0 2px #fff; }
.role-color-dot.supplier { background: #6366f1; }
.role-color-dot.admin { background: #f59e0b; }
.workflow-strip { margin: 0; padding: 8px 16px; border-bottom: 1px solid rgba(229,231,235,.6); background: rgba(243,244,246,.5); color: #6b7280; font: 600 10px/15px var(--mono); letter-spacing: .05em; text-transform: uppercase; }
.side-nav { flex: 1; overflow-y: auto; padding: 12px; }
.nav-list { display: block; }
.admin-nav-list { display: flex; flex-direction: column; gap: 16px; }
.nav-group { display: flex; flex-direction: column; gap: 4px; }
.nav-group-title { padding: 8px 12px 4px; margin: 0; color: #9ca3af; font: 700 10px/15px var(--mono); letter-spacing: .08em; text-transform: uppercase; }
.nav-link { display: flex; min-width: 0; align-items: center; justify-content: space-between; padding: 8px 12px; margin: 0 0 4px; border: 0 solid rgba(229,231,235,.8); border-radius: 12px; color: #4b5563; font-size: 12px; font-weight: 600; line-height: 16px; letter-spacing: -.025em; }
.admin-nav-list .nav-link { margin: 0; }
.nav-link:hover { color: #030712; background: rgba(229,231,235,.5); }
.nav-link.active { border: 1px solid rgba(229,231,235,.9); background: #fff; box-shadow: 0 1px 3px rgba(0,0,0,.06), 0 1px 1px rgba(0,0,0,.04); color: #030712; font-weight: 700; }
.nav-label { display: flex; min-width: 0; align-items: center; gap: 10px; overflow: hidden; }
.nav-label > svg { flex: 0 0 auto; color: #9ca3af; }
.nav-link.active .nav-label > svg { color: #030712; }
.nav-badge { flex: 0 0 auto; padding: 2px 6px; border-radius: 99px; color: #6b7280; background: #f3f4f6; font: 700 9px/1 var(--mono); letter-spacing: .05em; }
.nav-link.active .nav-badge { color: #fff; background: #18181b; }
.sidebar-footer { display: flex; flex-direction: column; gap: 10px; padding: 14px; border-top: 1px solid rgba(229,231,235,.8); background: rgba(255,255,255,.7); }
.role-metric { display: flex; flex-direction: column; padding: 12px; border: 1px solid rgba(229,231,235,.8); border-radius: 16px; background: rgba(249,250,251,.9); box-shadow: 0 1px 2px rgba(0,0,0,.01); }
.role-metric > span { margin-bottom: 6px; color: #9ca3af; font: 700 10px/15px var(--mono); letter-spacing: .05em; text-transform: uppercase; }
.role-metric > div { display: flex; align-items: baseline; justify-content: space-between; }
.sidebar-meta { display: flex; align-items: center; justify-content: space-between; }
.role-metric strong { color: #09090b; font: 800 16px/24px var(--mono); }
.top-up-link { color: #18181b; font: 700 11px/1.5 var(--mono); }
.top-up-link:hover, .table-link:hover { text-decoration: underline; }
.sidebar-meta { padding: 0 4px; color: #6b7280; font-size: 12px; font-weight: 400; line-height: 16px; }
.sidebar-meta a { display: flex; align-items: center; gap: 4px; color: #6b7280; font-size: 11px; font-weight: 500; line-height: 1.3333; }
.sla { display: flex; align-items: center; gap: 6px; color: #059669; font: 600 10px/1.3333 var(--mono); }
.sla i { width: 6px; height: 6px; border-radius: 50%; background: #10b981; }
.app-main { display: flex; min-width: 0; flex: 1; flex-direction: column; background: #f8f9fa; }
.topbar { position: relative; z-index: 20; display: flex; height: 56px; flex: 0 0 56px; align-items: center; gap: 0; padding: 0 32px; border-bottom: 1px solid rgba(229,231,235,.8); background: rgba(255,255,255,.92); backdrop-filter: blur(12px); }
.global-search { position: relative; display: flex; width: 448px; flex: 0 0 448px; align-items: center; }
.global-search > svg { position: absolute; left: 14px; color: #9ca3af; pointer-events: none; }
.global-search input { width: 100%; height: 34px; padding: 0 14px 0 36px; border: 1px solid rgba(229,231,235,.8); border-radius: 12px; outline: 0; background: rgba(249,250,251,.9); color: #111827; font-size: 12px; font-weight: 500; line-height: 16px; box-shadow: 0 1px 2px rgba(0,0,0,.01); }
.global-search input::placeholder { color: #9ca3af; }
.global-search input:focus { border-color: #111827; background: #fff; box-shadow: 0 0 0 2px rgba(17,24,39,.08); }
.topbar-actions { display: flex; flex: 0 0 auto; align-items: center; gap: 12px; margin-left: auto; }
.autopilot { display: flex; align-items: center; gap: 8px; padding: 4px 12px; border: 1px solid rgba(229,231,235,.8); border-radius: 99px; background: rgba(249,250,251,.9); color: #4b5563; font: 12px/16px var(--mono); letter-spacing: normal; white-space: nowrap; }
.language-button { display: flex; height: 32px; align-items: center; gap: 8px; padding: 0 10px; border: 1px solid rgba(229,231,235,.8); border-radius: 12px; background: rgba(249,250,251,.9); color: #4b5563; font: 500 12px/16px var(--sans); letter-spacing: normal; white-space: nowrap; }
.autopilot > span:first-child { width: 8px; height: 8px; flex: 0 0 8px; border-radius: 50%; background: #10b981; box-shadow: 0 0 0 2px rgba(16,185,129,.2); }
.autopilot-label { color: #374151; font: 700 11px/14.6667px var(--mono); letter-spacing: normal; }
.language-switcher { position: relative; }
.language-copy { display: flex; align-items: center; gap: 6px; }
.language-button { padding-right: 10px; padding-left: 10px; cursor: pointer; border-radius: 12px; font-family: inherit; font-weight: 500; }
.language-button:hover { background: #f3f4f6; }
.language-flag { font-size: 14px; }
.icon-button { display: inline-flex; width: 32px; height: 32px; align-items: center; justify-content: center; padding: 0; border: 0; border-radius: 11px; background: transparent; color: #6b7280; cursor: pointer; }
.icon-button:hover { color: #030712; background: #f3f4f6; }
.notification { position: relative; padding: 8px; border-radius: 12px; }
.notification-dot { position: absolute; top: 6px; right: 6px; width: 8px; height: 8px; border: 0; border-radius: 50%; background: #f59e0b; box-shadow: 0 0 0 2px #fff; }
.topbar-divider { width: 1px; height: 16px; margin: 0 2px; background: #e5e7eb; }
.profile { display: flex; align-items: center; gap: 10px; padding-left: 4px; }
.avatar { display: inline-flex; width: 30px; height: 30px; align-items: center; justify-content: center; border-radius: 50%; background: linear-gradient(45deg,#111827,#374151); color: #fff; font: 700 11px/1 var(--mono); }
.profile-copy { display: flex; flex-direction: column; }
.profile-copy strong { color: #030712; font-size: 12px; line-height: 1; }
.profile-copy small { margin-top: 2px; color: #9ca3af; font: 600 10px/1.25 var(--mono); }
.page-viewport { flex: 1; min-width: 0; padding: 40px; overflow-y: auto; }
.content-width { width: 100%; max-width: 1280px; margin: 0 auto; }
.overview-stack { display: flex; flex-direction: column; gap: 28px; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
@keyframes page-in { from { opacity: 0; transform: translateY(8px); } to { opacity: 1; transform: translateY(0); } }
.page-header { display: flex; align-items: center; justify-content: space-between; gap: 24px; margin-bottom: -12px; }
.page-heading-copy { min-width: 0; }
.page-heading-copy h1 { margin: 0; color: #030712; font-size: 28px; font-weight: 800; line-height: 1.333333; letter-spacing: -.025em; }
.page-heading-copy p { margin: 4px 0 0; color: #6b7280; font-size: 14px; font-weight: 500; line-height: 20px; }
.section-header p { margin: 4px 0 0; color: #6b7280; font-size: 12px; font-weight: 500; line-height: 16px; }
.page-actions { display: flex; flex: 0 0 auto; align-items: center; gap: 10px; }
.button { display: inline-flex; height: 34px; min-height: 34px; align-items: center; justify-content: center; gap: 6px; padding: 0 12px; border: 1px solid rgba(229,231,235,.9); border-radius: 12px; font-size: 12px; font-weight: 500; line-height: 16px; letter-spacing: -.025em; white-space: nowrap; transition: background 150ms,border-color 150ms,transform 100ms; }
.button:active { transform: scale(.98); }
.button-secondary { color: #111827; background: #fff; box-shadow: 0 1px 2px rgba(0,0,0,.03); }
.button-secondary:hover { border-color: #d1d5db; background: #f9fafb; }
.button-primary { border-color: #27272a; color: #fff; background: #09090b; box-shadow: 0 1px 2px rgba(0,0,0,.12),inset 0 1px rgba(255,255,255,.12); }
.button-primary:hover { background: #27272a; }
.button-warning { border-color: #451a03; color: #fff; background: #451a03; box-shadow: 0 1px 2px rgba(69,26,3,.18),inset 0 1px rgba(255,255,255,.1); }
.button-warning:hover { border-color: #78350f; background: #78350f; }
.conclusion { display: flex; align-items: center; gap: 12px; padding: 10px 16px; border: 1px solid; border-radius: 12px; font-size: 12px; font-weight: 500; line-height: 16px; box-shadow: 0 1px 2px rgba(0,0,0,.01); }
.conclusion-text { line-height: 1.375; }
.conclusion svg { flex: 0 0 auto; }
.conclusion-healthy svg { color: oklch(59.6% .145 163.225); }
.conclusion-healthy { border-color: oklch(90.5% .093 164.15 / .8); color: oklch(37.8% .077 168.94); background: oklch(97.9% .021 166.113 / .7); }
.conclusion-warning { border-color: #fde68a; color: #78350f; background: rgba(255,251,235,.9); }
.metric-grid { display: grid; grid-template-columns: repeat(4,minmax(0,1fr)); gap: 20px; }
.metric-card, .panel { border: 1px solid rgba(229,231,235,.8); border-radius: 16px; background: #fff; box-shadow: 0 1px 3px 0 rgba(0,0,0,.02), 0 1px 2px -1px rgba(0,0,0,.02); }
.metric-card { min-width: 0; padding: 24px; transition: border-color 150ms; }
.metric-card > :not(:last-child) { margin-bottom: 10px; }
.metric-card:hover { border-color: #d1d5db; }
.metric-label-row { display: flex; min-width: 0; align-items: center; justify-content: space-between; gap: 8px; }
.metric-label { color: #9ca3af; font: 700 11px/1.5 var(--mono); letter-spacing: .05em; text-transform: uppercase; }
.metric-value-row { display: flex; min-width: 0; align-items: baseline; gap: 8px; padding-top: 2px; }
.metric-value-row strong { overflow-wrap: anywhere; color: #030712; font: 800 30px/1.2 var(--mono); letter-spacing: -.025em; }
.metric-unit { color: #9ca3af; font-size: 12px; font-weight: 600; letter-spacing: normal; }
.metric-meta { display: flex; min-width: 0; align-items: center; gap: 8px; padding-top: 2px; line-height: 16px; }
.trend { flex: 0 1 auto; padding: 2px 8px; border: 1px solid rgba(229,231,235,.7); border-radius: 6px; color: #4b5563; background: #f3f4f6; font: 600 11px/1.3333 var(--mono); }
.trend-positive { border-color: rgba(167,243,208,.7); color: #047857; background: #ecfdf5; }
.metric-subtitle { min-width: 0; overflow: hidden; color: #6b7280; font-size: 11px; font-weight: 500; line-height: 1.3333; text-overflow: ellipsis; white-space: nowrap; }
.badge-success, .badge-warning, .badge-error, .badge-neutral, .badge-brand, .badge-accent, .tier { display: inline-flex; flex: 0 0 auto; padding: 2px 8px; border: 1px solid rgba(167,243,208,.8); border-radius: 99px; color: #065f46; background: #ecfdf5; font: 600 10px/1 var(--mono); letter-spacing: .05em; text-transform: uppercase; }
.badge-warning { border-color: #fde68a; color: #92400e; background: #fffbeb; }
.badge-error { border-color: #fecaca; color: #9f1239; background: #fff1f2; }
.badge-neutral, .tier { border-color: rgba(229,231,235,.8); color: #374151; background: rgba(243,244,246,.8); }
.badge-brand { border-color: #27272a; color: #f4f4f5; background: #18181b; }
.badge-accent { border-color: rgba(228,228,231,.9); color: #27272a; background: #f4f4f5; }
.status { display: inline-flex; flex: 0 0 auto; align-items: center; gap: 6px; color: #111827; font-size: 12px; font-weight: 500; line-height: 16px; letter-spacing: -.025em; white-space: nowrap; }
.status-label { color: #111827; font-weight: 600; }
.status-dot { width: 8px; height: 8px; border-radius: 50%; background: #10b981; box-shadow: 0 0 0 4px rgba(16,185,129,.1); }
.status-warning { color: #92400e; }
.status-warning .status-dot { background: #f59e0b; box-shadow: 0 0 0 4px rgba(245,158,11,.15); }
.status-neutral { color: #6b7280; }
.attention { display: flex; align-items: center; justify-content: space-between; gap: 20px; padding: 20px; border: 1px solid #fde68a; border-radius: 16px; color: #78350f; background: #fffbeb; box-shadow: 0 1px 2px rgba(0,0,0,.02); }
.attention-copy { display: flex; align-items: flex-start; gap: 14px; }
.attention-copy svg { flex: 0 0 auto; margin-top: 2px; color: #d97706; }
.attention h4, .attention p { margin: 0; }
.attention h4 { font-size: 14px; }
.attention p { margin-top: 4px; font-size: 12px; line-height: 1.5; }
.admin-visually-hidden { position: absolute; width: 1px; height: 1px; padding: 0; overflow: hidden; clip: rect(0,0,0,0); white-space: nowrap; border: 0; }
.admin-supply-stack { display: flex; flex-direction: column; gap: 0; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.admin-supply-header { margin-bottom: 16px; }
.admin-supply-conclusion { margin: 0 0 28px; }
.admin-supply-metrics { gap: 16px; }
.admin-supply-metrics .metric-card { min-height: 124px; padding: 24px; border-color: rgba(229,231,235,.8); border-radius: 16px; box-shadow: 0 1px 3px rgba(0,0,0,.02); }
.admin-supply-metrics { margin-bottom: 24px; }
.admin-supply-metrics .metric-value-row { padding-top: 2px; }
.admin-supply-metrics .metric-value-row strong { font-size: 30px; }
.admin-supply-metrics .metric-subtitle { white-space: normal; }
.admin-supply-nodes-panel.panel { padding: 24px; }
.admin-supply-table-scroll { width: 100%; margin-top: 16px; overflow-x: auto; }
.admin-supply-table { width: 100%; min-width: 900px; border-collapse: collapse; table-layout: auto; font: 400 12px/16px var(--mono); text-align: left; }
.admin-supply-table-head { visibility: hidden; height: auto; }
.admin-supply-table-head th { height: auto; padding: 0 0 12px; border: 0; font: 600 10px/13.3333px var(--mono); }
.admin-supply-table td { max-width: none; padding: 14px 0; overflow: visible; border-bottom: 0; vertical-align: middle; white-space: normal; text-overflow: clip; }
.admin-supply-table tbody tr { border-bottom: 1px solid #f3f4f6; }
.admin-supply-table tbody tr:last-child { border-bottom: 0; }
.admin-supply-table tbody tr:hover { background: rgba(249,250,251,.82); }
.admin-supply-cluster-name { color: #111827; font: 700 12px/16px var(--sans); }
.admin-supply-source { color: #374151; font: 500 12px/16px var(--sans); }
.admin-supply-hardware { color: #374151; font: 400 12px/16px var(--mono); }
.admin-supply-region { color: #6b7280; font: 400 12px/16px var(--mono); }
.admin-supply-utilization { color: #111827; font: 700 12px/16px var(--mono); }
.admin-supply-attestation { color: #047857; font: 600 12px/16px var(--mono); }
.admin-supply-table td:last-child { text-align: right; font-family: var(--sans); }
.admin-supply-status { overflow: visible !important; color: #111827; font: 500 12px/16px var(--sans); letter-spacing: -.025em; }
.admin-capacity-stack { display: flex; flex-direction: column; gap: 0; padding-bottom: 0; animation: page-in 300ms ease-out both; }
.admin-capacity-header { margin-bottom: 16px; }
.admin-capacity-autopilot { display: inline-flex; height: 34px; min-height: 34px; flex: 0 0 auto; align-items: center; gap: 6px; padding: 0 12px; border: 1px solid #27272a; border-radius: 12px; color: #fff; background: #09090b; box-shadow: 0 1px 2px rgba(0,0,0,.12), inset 0 1px rgba(255,255,255,.12); cursor: default; font: 500 12px/16px var(--sans); letter-spacing: -.025em; }
.admin-capacity-conclusion { margin: 0 0 28px; }
.admin-capacity-metrics { gap: 16px; margin-bottom: 24px; }
.admin-capacity-metrics .metric-card { min-height: 130px; padding: 24px; border-color: rgba(229,231,235,.8); border-radius: 16px; box-shadow: 0 1px 3px rgba(0,0,0,.02); }
.admin-capacity-metrics .metric-label { display: none; }
.admin-capacity-metrics .metric-card:nth-child(4) .metric-label-row { justify-content: flex-end; }
.admin-capacity-metrics .metric-value-row { padding-top: 2px; }
.admin-capacity-metrics .metric-value-row strong { font-size: 30px; }
.admin-capacity-metrics .metric-subtitle:empty { display: none; }
.admin-capacity-metrics .metric-meta { padding-top: 2px; }
.admin-capacity-models-panel.panel { min-height: 260px; padding: 24px; }
.admin-capacity-table-scroll { width: 100%; margin-top: 16px; overflow-x: auto; }
.admin-capacity-table { width: 100%; min-width: 900px; border-collapse: collapse; table-layout: auto; font: 400 12px/16px var(--mono); text-align: left; }
.admin-capacity-table-head { visibility: visible; height: auto; }
.admin-capacity-table-head th { height: auto; padding: 0 0 12px; border: 0; font: 600 10px/13.3333px var(--mono); }
.admin-capacity-table td { padding: 14px 0; border-bottom: 0; vertical-align: middle; white-space: nowrap; }
.admin-capacity-table tbody tr { border-bottom: 1px solid #f3f4f6; }
.admin-capacity-table tbody tr:last-child { border-bottom: 0; }
.admin-capacity-table tbody tr:hover { background: rgba(249,250,251,.82); }
.admin-capacity-table td:last-child { padding-right: 0; text-align: right; }
.admin-capacity-model { color: #111827; font: 700 12px/16px var(--sans); }
.admin-capacity-provisioned, .admin-capacity-latency, .admin-capacity-action { color: #6b7280; }
.admin-capacity-action { font-family: var(--sans); }
.admin-capacity-active { color: #111827; }
.admin-capacity-headroom { color: #047857; font-weight: 700; }
.admin-capacity-headroom-degraded { color: #b45309; }
.admin-capacity-status { overflow: visible !important; color: #111827; font: 500 12px/16px var(--sans); letter-spacing: -.025em; }
.admin-capacity-status-degraded { color: #92400e; }
.admin-capacity-status-degraded .status-dot { background: #f59e0b; box-shadow: 0 0 0 4px rgba(245,158,11,.15); }
.admin-demand-stack { display: flex; flex-direction: column; gap: 0; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.admin-demand-header { margin-bottom: 16px; }
.admin-demand-conclusion { margin: 0 0 28px; }
.admin-demand-metrics { gap: 16px; margin-bottom: 24px; }
.admin-demand-metrics .metric-card { min-height: 130px; padding: 24px; border-color: rgba(229,231,235,.8); border-radius: 16px; box-shadow: 0 1px 3px rgba(0,0,0,.02); }
.admin-demand-metrics .metric-label { position: absolute; width: 1px; height: 1px; padding: 0; overflow: hidden; clip: rect(0,0,0,0); white-space: nowrap; border: 0; }
.admin-demand-metrics .metric-value-row { padding-top: 2px; }
.admin-demand-metrics .metric-value-row strong { font-size: 30px; }
.admin-demand-metrics .metric-subtitle { white-space: normal; }
.admin-demand-metrics .metric-subtitle:empty { display: none; }
.admin-demand-panel.panel { min-height: 216px; padding: 24px; }
.admin-demand-table-heading { margin-bottom: 0; }
.admin-demand-table-scroll { width: 100%; margin-top: 16px; overflow-x: auto; }
.admin-demand-table { width: 100%; min-width: 900px; border-collapse: collapse; table-layout: auto; font: 400 12px/16px var(--mono); text-align: left; }
.admin-demand-table-head th { height: auto; padding: 0 0 12px; border: 0; color: #9ca3af; font: 600 10px/13.3333px var(--mono); letter-spacing: .04em; text-align: left; white-space: nowrap; }
.admin-demand-table th:last-child { text-align: right; }
.admin-demand-table td { padding: 14px 0; border-bottom: 0; vertical-align: middle; white-space: nowrap; }
.admin-demand-table tbody tr { border-bottom: 1px solid #f3f4f6; }
.admin-demand-table tbody tr:last-child { border-bottom: 0; }
.admin-demand-table tbody tr:hover { background: rgba(249,250,251,.82); }
.admin-demand-tenant { color: #111827; font: 700 12px/16px var(--sans); }
.admin-demand-tokens, .admin-demand-spend { color: #111827; font-weight: 600; }
.admin-demand-model { color: #6b7280; font-family: var(--sans); }
.admin-demand-model-spend { padding-right: 0; color: #047857; font-weight: 700; text-align: right; }
.admin-models-stack { display: flex; flex-direction: column; gap: 0; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.admin-models-header { margin-bottom: 16px; }
.admin-models-conclusion { margin: 0 0 28px; }
.admin-models-panel.panel { min-height: 352px; padding: 24px; }
.admin-models-table-scroll { width: 100%; margin-top: 8px; overflow-x: auto; }
.admin-models-table { width: 100%; min-width: 900px; border-collapse: collapse; table-layout: fixed; font: 400 12px/16px var(--mono); text-align: left; }
.admin-models-table-head { visibility: visible; height: auto; }
.admin-models-table-head th { padding: 0 8px 10px; border: 0; border-bottom: 1px solid #f3f4f6; color: #9ca3af; font: 600 10px/14px var(--sans); text-align: left; vertical-align: bottom; white-space: normal; }
.admin-models-table-head th:nth-child(1) { width: 23%; }
.admin-models-table-head th:nth-child(2) { width: 17%; }
.admin-models-table-head th:nth-child(3) { width: 11%; }
.admin-models-table-head th:nth-child(4) { width: 25%; }
.admin-models-table-head th:nth-child(5) { width: 8%; }
.admin-models-table-head th:nth-child(6) { width: 8%; }
.admin-models-table-head th:nth-child(7) { width: 8%; padding-right: 0; }
.admin-models-table td { padding: 13px 8px; border-bottom: 0; vertical-align: middle; white-space: nowrap; }
.admin-models-table tbody tr { border-bottom: 1px solid #f3f4f6; }
.admin-models-table tbody tr:last-child { border-bottom: 0; }
.admin-models-table tbody tr:hover { background: rgba(249,250,251,.82); }
.admin-models-table td:last-child { padding-right: 0; text-align: right; }
.admin-models-name { color: #111827; font: 700 12px/16px var(--sans); }
.admin-models-price { color: #111827; font-weight: 700; }
.admin-models-context, .admin-models-latency { color: #6b7280; }
.admin-models-tier-list { display: flex; align-items: center; gap: 4px; }
.admin-models-availability { color: #047857; font-weight: 700; }
.admin-models-status { overflow: visible !important; color: #111827; font: 500 12px/16px var(--sans); }
.admin-models-status.status-warning { color: #92400e; }
.admin-models-status.status-warning .status-label { color: #92400e; }
.admin-models-status.status-warning .status-dot { background: #f59e0b; box-shadow: 0 0 0 4px rgba(245,158,11,.15); }
.admin-revenue-stack { display: flex; flex-direction: column; gap: 0; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.admin-revenue-header { margin-bottom: 16px; }
.admin-revenue-header .page-heading-copy h1 { line-height: 32px; }
.admin-revenue-export { display: inline-flex; width: 36px; height: 34px; min-height: 34px; flex: 0 0 auto; align-items: center; justify-content: center; border: 1px solid rgba(229,231,235,.9); border-radius: 12px; background: #fff; box-shadow: 0 1px 2px rgba(0,0,0,.03); color: #111827; cursor: pointer; transition: background 150ms,border-color 150ms,transform 100ms; }
.admin-revenue-export:hover { border-color: #d1d5db; background: #f9fafb; }
.admin-revenue-export:active { background: #f3f4f6; transform: scale(.98); }
.admin-revenue-conclusion { margin: 0 0 52px; }
.admin-revenue-metrics { gap: 16px; margin-bottom: 24px; }
.admin-revenue-metrics .metric-card { min-height: 130px; padding: 24px; border-color: rgba(229,231,235,.8); border-radius: 16px; box-shadow: 0 1px 3px rgba(0,0,0,.02); }
.admin-revenue-metrics .metric-card:hover { border-color: rgba(209,213,219,.9); }
.admin-revenue-metrics .metric-label { display: none; }
.admin-revenue-metrics .metric-value-row { padding-top: 2px; }
.admin-revenue-metrics .metric-value-row strong { font-size: 30px; }
.admin-revenue-metrics .metric-subtitle { white-space: nowrap; }
.admin-revenue-panel.panel { padding: 24px; overflow: hidden; }
.admin-revenue-table-scroll { width: 100%; margin-top: 16px; overflow-x: auto; }
.admin-revenue-table { width: 100%; border-collapse: collapse; table-layout: auto; font: 400 12px/16px var(--mono); text-align: left; }
.admin-revenue-table-head { height: auto; }
.admin-revenue-table-head tr { border-bottom: 1px solid #f3f4f6; }
.admin-revenue-table-head th { height: auto; padding: 0 0 12px; border: 0; font: 600 10px/13.3333px var(--mono); }
.admin-revenue-table td { padding: 14px 0; border-bottom: 0; vertical-align: middle; white-space: nowrap; }
.admin-revenue-table tbody tr { border-bottom: 1px solid #f3f4f6; }
.admin-revenue-table tbody tr:last-child { border-bottom: 0; }
.admin-revenue-table tbody tr:hover { background: rgba(249,250,251,.7); }
.admin-revenue-table td:last-child { text-align: right; }
.admin-revenue-model { color: #111827; font: 700 12px/16px var(--sans); }
.admin-revenue-gmv { color: #030712; font-weight: 700; }
.admin-revenue-tokens { color: #374151; }
.admin-revenue-payout { color: #4b5563; }
.admin-revenue-net, .admin-revenue-margin { color: #047857; font-weight: 700; }
.admin-settlements-stack { display: flex; min-width: 0; flex-direction: column; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.admin-settlements-header { margin-bottom: 16px; }
.admin-settlements-conclusion { margin: 0 0 28px; }
.admin-settlements-panel.panel { padding: 24px; overflow: hidden; }
.admin-settlements-panel-heading { display: flex; flex-direction: column; gap: 3px; }
.admin-settlements-panel-heading h2 { margin: 0; color: #111827; font: 700 16px/22px var(--sans); }
.admin-settlements-panel-heading p { margin: 0; color: #6b7280; font: 400 12px/16px var(--sans); }
.admin-settlements-table-scroll { width: 100%; margin-top: 20px; overflow-x: auto; }
.admin-settlements-table { width: 100%; min-width: 1080px; border-collapse: collapse; table-layout: auto; text-align: left; font: 400 12px/16px var(--mono); }
.admin-settlements-table-head tr { border-bottom: 1px solid #f3f4f6; }
.admin-settlements-table-head th { padding: 0 12px 12px 0; border: 0; color: #9ca3af; font: 600 10px/14px var(--mono); text-transform: uppercase; white-space: nowrap; }
.admin-settlements-table-head th:last-child { width: 180px; padding-right: 0; text-align: right; }
.admin-settlements-table td { padding: 14px 12px 14px 0; border: 0; color: #4b5563; vertical-align: middle; white-space: nowrap; }
.admin-settlements-table tbody tr { border-bottom: 1px solid #f3f4f6; }
.admin-settlements-table tbody tr:last-child { border-bottom: 0; }
.admin-settlements-table tbody tr:hover { background: rgba(249,250,251,.82); }
.admin-settlements-id, .admin-settlements-payout { color: #111827 !important; font-weight: 700 !important; }
.admin-settlements-period, .admin-settlements-tokens { color: #6b7280 !important; }
.admin-settlements-suppliers { color: #374151 !important; }
.admin-settlements-payout { font-family: var(--mono) !important; }
.admin-settlements-action { padding-right: 0 !important; text-align: right; }
.admin-settlements-approve { min-height: 30px; padding: 6px 10px; font-size: 11px; }
.admin-settlements-completed { color: #9ca3af; font: 400 11px/16px var(--mono); }
.admin-customers-stack { display: flex; flex-direction: column; gap: 0; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.admin-customers-header { margin-bottom: 16px; }
.admin-customers-conclusion { margin: 0 0 28px; }
.admin-customers-panel.panel { padding: 24px; }
.admin-customers-panel-header h3, .admin-customers-panel-header p { margin: 0; }
.admin-customers-panel-header h3 { color: #030712; font: 700 16px/24px var(--sans); }
.admin-customers-panel-header p { margin-top: 0; color: #6b7280; font: 400 12px/16px var(--sans); }
.admin-customers-table-scroll { width: 100%; margin-top: 16px; overflow-x: auto; }
.admin-customers-table { width: 100%; min-width: 860px; border-collapse: collapse; table-layout: auto; font: 400 12px/16px var(--mono); text-align: left; }
.admin-customers-table thead tr { border-bottom: 1px solid #f3f4f6; }
.admin-customers-table th { padding: 0 0 12px; border: 0; color: #9ca3af; font: 600 10px/13.3333px var(--mono); letter-spacing: .05em; text-transform: uppercase; white-space: nowrap; }
.admin-customers-table td { padding: 14px 0; border-bottom: 0; vertical-align: middle; white-space: nowrap; }
.admin-customers-table tbody tr { border-bottom: 1px solid #f3f4f6; }
.admin-customers-table tbody tr:last-child { border-bottom: 0; }
.admin-customers-table tbody tr:hover { background: rgba(249,250,251,.82); }
.admin-customers-name { color: #111827; font: 700 12px/16px var(--sans); }
.admin-customers-email { color: #6b7280; font: 400 12px/16px var(--sans); }
.admin-customers-keys { color: #374151; }
.admin-customers-spend { color: #030712; font-weight: 700; }
.admin-customers-balance { color: #047857; font-weight: 700; }
.admin-customers-risk, .admin-customers-status { font-family: var(--sans); }
.admin-customers-table td:last-child { padding-right: 0; text-align: right; }
.admin-suppliers-stack { display: flex; min-width: 0; flex-direction: column; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.admin-suppliers-header { margin-bottom: 16px; }
.admin-suppliers-conclusion { margin: 0 0 28px; }
.admin-suppliers-panel.panel { padding: 24px; }
.admin-suppliers-panel-heading h2 { margin: 0; color: #111827; font: 700 16px/22px var(--sans); }
.admin-suppliers-table-scroll { width: 100%; margin-top: 16px; overflow-x: auto; }
.admin-suppliers-table { width: 100%; min-width: 1050px; border-collapse: collapse; table-layout: auto; text-align: left; font: 400 12px/16px var(--mono); }
.admin-suppliers-table-head tr { border-bottom: 1px solid #f3f4f6; }
.admin-suppliers-table-head th { padding: 0 12px 12px 0; border: 0; color: #9ca3af; font: 600 10px/14px var(--mono); text-transform: uppercase; white-space: nowrap; }
.admin-suppliers-table-head th:last-child { padding-right: 0; text-align: right; }
.admin-suppliers-table td { padding: 14px 12px 14px 0; border: 0; color: #4b5563; vertical-align: middle; white-space: nowrap; }
.admin-suppliers-table tbody tr { border-bottom: 1px solid #f3f4f6; }
.admin-suppliers-table tbody tr:last-child { border-bottom: 0; }
.admin-suppliers-table tbody tr:hover { background: rgba(249,250,251,.82); }
.admin-suppliers-name { color: #111827 !important; font: 700 12px/16px var(--sans) !important; }
.admin-suppliers-gpus { color: #374151 !important; font-family: var(--sans) !important; }
.admin-suppliers-uptime, .admin-suppliers-earnings { color: #047857 !important; font-weight: 700 !important; }
.admin-suppliers-share { color: #111827 !important; font-weight: 700 !important; }
.admin-suppliers-status-cell { padding-right: 0 !important; text-align: right; }
.admin-suppliers-status { letter-spacing: 0; }
.admin-overview-stack { display: flex; flex-direction: column; gap: 28px; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.admin-overview-header { margin-bottom: -12px; }
.admin-overview-actions { gap: 10px; }
.admin-overview-icon-action { display: inline-flex; width: 36px; height: 36px; min-height: 36px; align-items: center; justify-content: center; padding: 0; line-height: 0; }
.admin-overview-icon-action svg { display: block; }
.admin-overview-icon-action-primary { border-color: #27272a; border-radius: 12px; color: #fff; background: #09090b; box-shadow: 0 1px 2px rgba(0,0,0,.12), inset 0 1px rgba(255,255,255,.12); }
.admin-overview-icon-action-primary:hover { background: #27272a; }
.admin-overview-conclusion { margin: 0; }
.admin-overview-metrics .metric-card { padding: 24px; border-color: rgba(229,231,235,.8); border-radius: 16px; box-shadow: 0 1px 3px rgba(0,0,0,.02); }
.admin-overview-metrics .metric-label { display: none; }
.admin-overview-metrics .metric-subtitle:empty { display: none; }
.admin-overview-metrics .metric-value-row { padding-top: 2px; }
.admin-overview-metrics .metric-value-row strong { font-size: 30px; }
.admin-overview-metrics .metric-meta { padding-top: 2px; }
.admin-overview-attention { display: flex; min-height: 76px; align-items: center; gap: 12px; padding: 20px; border: 1px solid #fde68a; border-radius: 16px; color: #d97706; background: #fffbeb; box-shadow: 0 1px 2px rgba(0,0,0,.02); }
.admin-overview-attention-indicator { width: 28px; height: 34px; margin-left: auto; border-radius: 12px; background: #451a03; }
.admin-overview-events-panel { padding: 28px; }
.admin-overview-panel-toolbar, .admin-overview-stat-toolbar { display: flex; align-items: center; justify-content: space-between; gap: 16px; }
.admin-overview-panel-toolbar { min-height: 28px; margin-bottom: 20px; }
.admin-overview-events-panel .admin-overview-panel-toolbar { justify-content: flex-end; }
.admin-overview-panel-arrow { display: inline-flex; width: 34px; height: 34px; align-items: center; justify-content: center; border-radius: 10px; color: #6b7280; }
.admin-overview-panel-arrow:hover { color: #030712; background: #f3f4f6; }
.admin-overview-stat-panel .admin-overview-panel-arrow { width: auto; height: auto; border-radius: 0; color: #18181b; font: 700 16px/16px var(--mono); }
.admin-overview-stat-panel .admin-overview-panel-arrow:hover { color: #6b7280; background: transparent; }
.admin-event-list { display: flex; flex-direction: column; gap: 12px; }
.admin-event-item { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; padding: 16px; border: 1px solid #f3f4f6; border-radius: 12px; background: #f9fafb; font-size: 12px; line-height: 16px; }
.admin-event-content { min-width: 0; }
.admin-event-heading { display: flex; min-width: 0; align-items: center; gap: 8px; }
.admin-event-heading { margin-bottom: 4px; }
.admin-event-heading strong { min-width: 0; color: #111827; font-size: 12px; font-weight: 700; line-height: 16px; }
.admin-event-item time { flex: 0 0 auto; color: #9ca3af; font: 500 10px/15px var(--mono); white-space: nowrap; }
.admin-event-item p { margin: 0 0 4px; color: #4b5563; font-size: 11px; font-weight: 400; line-height: 1.625; }
.admin-event-item .admin-event-impact { display: flex; align-items: center; gap: 12px; padding-top: 4px; font: 400 11px/1.3333 var(--mono); }
.admin-event-impact-primary { color: #047857; font-weight: 600; }
.admin-event-impact-separator { color: #9ca3af; }
.admin-event-impact-secondary { color: #6b7280; }
.admin-event-tag { display: inline-flex; flex: 0 0 auto; padding: 2px 8px; border: 1px solid; border-radius: 99px; font: 600 10px/1 var(--mono); letter-spacing: .05em; }
.admin-event-tag-capacity { border-color: #27272a; color: #fff; background: #18181b; }
.admin-event-tag-failover { border-color: #fde68a; color: #92400e; background: #fffbeb; }
.admin-event-tag-economics { border-color: rgba(167,243,208,.8); color: #047857; background: #ecfdf5; }
.admin-overview-lower-grid { display: grid; grid-template-columns: repeat(2,minmax(0,1fr)); gap: 20px; }
.admin-overview-stat-panel { min-width: 0; min-height: 194px; }
.admin-overview-stat-toolbar { min-height: 20px; color: #4b5563; }
.admin-overview-stat-title { display: flex; align-items: center; gap: 8px; margin: 0; color: #111827; font-size: 14px; font-weight: 700; line-height: 20px; }
.admin-overview-stat-list { display: flex; flex-direction: column; gap: 8px; padding-top: 4px; }
.admin-overview-stat-row { display: flex; min-height: 32px; align-items: center; justify-content: space-between; box-sizing: border-box; padding: 8px; border-radius: 8px; color: #111827; background: #f9fafb; font: 400 12px/16px var(--mono); }
.admin-overview-stat-value { font-weight: 700; text-align: right; }
.admin-overview-stat-row-emphasis { color: #b45309; background: #fffbeb; }
.panel { padding: 28px; overflow: hidden; }
.admin-overview-stat-panel { padding: 24px; }
.section-header { display: flex; align-items: center; justify-content: space-between; gap: 20px; margin-bottom: 20px; }
.section-header h2, .section-header h3 { margin: 0; color: #030712; font-size: 16px; font-weight: 700; }
.section-header p { margin-top: 2px; }
.ghost-link { display: inline-flex; flex: 0 0 auto; height: 34px; min-height: 34px; align-items: center; gap: 6px; padding: 0 12px; border-radius: 12px; color: #4b5563; font-size: 12px; font-weight: 600; line-height: 16px; letter-spacing: -.025em; }
.ghost-link:hover { color: #030712; background: #f3f4f6; }
.table-scroll { width: 100%; overflow-x: auto; overscroll-behavior-x: contain; }
table { width: 100%; border-collapse: collapse; text-align: left; font-size: 12px; line-height: 16px; }
thead tr { border-bottom: 1px solid #f3f4f6; }
th { padding: 0 0 14px; color: #9ca3af; font: 600 10px/13.3333px var(--mono); letter-spacing: .05em; text-transform: uppercase; }
td { padding: 16px 0; border-bottom: 0; color: #374151; white-space: normal; }
tbody tr { border-bottom: 1px solid #f3f4f6; }
tbody tr:last-child { border-bottom: 0; }
tbody tr:hover { background: rgba(249,250,251,.82); }
.align-right { text-align: right; }
.model-cell { display: flex; align-items: center; gap: 10px; }
.model-mark, .activity-icon { display: inline-flex; flex: 0 0 auto; align-items: center; justify-content: center; border: 1px solid rgba(229,231,235,.9); background: #f9fafb; }
.model-mark { width: 26px; height: 26px; border-radius: 12px; color: #374151; background: #f3f4f6; font: 700 10px/1.3333 var(--mono); }
.model-cell > span:last-child { display: flex; flex-direction: column; }
.model-cell strong { color: #030712; font-size: 12px; }
.model-cell small { margin-top: 0; color: #9ca3af; font: 600 10px/1.3333 var(--mono); }
.tier { letter-spacing: .05em; }
.mono { font-family: var(--mono); font-variant-numeric: tabular-nums; }
.strong { color: #111827; font-weight: 700; }
.table-link { color: #18181b; font: 700 12px/16px var(--mono); }
.activity-list { display: flex; flex-direction: column; gap: 12px; }
.activity-item { display: flex; align-items: flex-start; justify-content: space-between; gap: 16px; padding: 16px; border: 1px solid #f3f4f6; border-radius: 16px; background: rgba(249,250,251,.82); }
.activity-main { display: flex; min-width: 0; align-items: flex-start; gap: 14px; }
.activity-icon { width: 30px; height: 30px; margin-top: 2px; border-radius: 12px; color: #4b5563; background: #fff; }
.activity-item:nth-child(1) .activity-icon { color: #059669; }
.activity-item:nth-child(2) .activity-icon { color: #d97706; }
.activity-copy { min-width: 0; }
.activity-copy strong { display: block; color: #030712; font-size: 12px; line-height: 16px; }
.activity-copy p { margin: 2px 0 0; color: #6b7280; font-size: 11px; font-weight: 500; line-height: 16.5px; }
.activity-item time { color: #9ca3af; font: 500 10px/15px var(--mono); white-space: nowrap; }
.supplier-overview-stack { display: flex; flex-direction: column; gap: 28px; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.supplier-page-header { align-items: stretch; flex-direction: column; gap: 16px; margin-bottom: 0; }
.supplier-page-header-row { display: flex; align-items: center; justify-content: space-between; gap: 24px; }
.supplier-page-actions { gap: 10px; }
.supplier-icon-action { width: 36px; height: 36px; min-height: 36px; padding: 0; }
.supplier-icon-action-primary { border-color: #27272a; border-radius: 12px; color: #fff; background: #09090b; box-shadow: 0 1px 2px rgba(0,0,0,.12), inset 0 1px rgba(255,255,255,.12); cursor: pointer; }
.supplier-icon-action-primary:hover { background: #27272a; }
.supplier-attention { margin: 0; }
.supplier-metrics { gap: 20px; }
.supplier-metrics .metric-card { min-height: 146px; }
.supplier-metrics .metric-label { font: 700 11px/1.5 var(--mono); letter-spacing: .05em; }
.supplier-metrics .status { gap: 4px; font-size: 10px; line-height: 15px; }
.supplier-metrics .status-dot { width: 7px; height: 7px; box-shadow: 0 0 0 3px rgba(16,185,129,.1); }
.supplier-metrics .metric-value-row strong { overflow-wrap: normal; white-space: nowrap; }
.supplier-metrics .metric-meta { min-height: 16px; }
.supplier-cluster-alert { display: flex; min-height: 58px; align-items: center; gap: 14px; padding: 20px; border: 1px solid #fde68a; border-radius: 16px; color: #78350f; background: #fffbeb; box-shadow: 0 1px 2px rgba(0,0,0,.02); }
.supplier-cluster-alert svg { flex: 0 0 auto; color: #d97706; }
.supplier-cluster-alert strong { color: #451a03; font: 700 14px/20px var(--sans); }
.supplier-cluster-alert-indicator { width: 28px; height: 34px; margin-left: auto; border-radius: 12px; background: #451a03; }
.supplier-nodes-panel { padding: 28px; }
.supplier-nodes-heading { display: flex; align-items: center; justify-content: space-between; gap: 20px; margin-bottom: 20px; }
.supplier-nodes-heading h2 { visibility: hidden; margin: 0; color: #030712; font-size: 16px; font-weight: 700; }
.supplier-panel-link { display: inline-flex; width: 34px; height: 34px; align-items: center; justify-content: center; border-radius: 10px; color: #6b7280; }
.supplier-panel-link:hover { color: #030712; background: #f3f4f6; }
.supplier-table-head { visibility: hidden; border-bottom: 1px solid #f3f4f6; color: #9ca3af; font: 600 10px/13px var(--mono); letter-spacing: .05em; text-transform: uppercase; }
.supplier-table-head th { padding: 0; font-weight: 600; white-space: nowrap; }
.supplier-node-table { width: 100%; }
.supplier-node-table td { padding: 14px 0; vertical-align: middle; }
.supplier-node-table td:first-child { padding-left: 0; }
.supplier-node-table td:last-child { padding-right: 0; }
.supplier-node-name, .supplier-node-hardware { display: flex; min-width: 0; flex-direction: column; gap: 0; }
.supplier-node-name strong { overflow: hidden; color: #111827; font: 700 12px/16px var(--sans); text-overflow: ellipsis; white-space: nowrap; }
.supplier-node-hardware strong { color: #111827; font: 600 12px/16px var(--sans); }
.supplier-node-name small { color: #9ca3af; font: 400 10px/15px var(--mono); }
.supplier-node-hardware small { color: #6b7280; font: 400 10px/15px var(--mono); }
.supplier-node-model { color: #374151; font: 400 12px/16px var(--sans); overflow-wrap: anywhere; }
.supplier-node-number, .supplier-node-earnings { color: #111827; font: 700 12px/16px var(--mono); white-space: nowrap; }
.supplier-node-temperature-warn { color: #d97706; }
.supplier-node-earnings { color: #047857; }
.supplier-node-status { display: inline-flex; align-items: center; gap: 6px; color: #111827; font: 500 12px/16px var(--sans); letter-spacing: -.025em; white-space: nowrap; }
.supplier-node-status-dot { width: 8px; height: 8px; border-radius: 50%; }
.supplier-node-status-online { color: #047857; }
.supplier-node-status-online .supplier-node-status-dot { background: #10b981; box-shadow: 0 0 0 4px rgba(16,185,129,.1); }
.supplier-node-status-degraded { color: #92400e; }
.supplier-node-status-degraded .supplier-node-status-dot { background: #f59e0b; box-shadow: 0 0 0 4px rgba(245,158,11,.15); }
.supplier-modal-backdrop { position: fixed; z-index: 60; inset: 0; display: flex; align-items: center; justify-content: center; padding: 24px; background: rgba(17,24,39,.38); backdrop-filter: blur(4px); }
.supplier-install-modal { width: min(100%, 520px); padding: 24px; border: 1px solid rgba(229,231,235,.9); border-radius: 16px; background: #fff; box-shadow: 0 24px 60px rgba(17,24,39,.18); }
.supplier-install-header { display: flex; align-items: center; justify-content: space-between; gap: 16px; }
.supplier-install-header h2 { margin: 0; color: #030712; font-size: 18px; line-height: 24px; }
.supplier-install-description { margin: 16px 0; color: #6b7280; font-size: 12px; line-height: 18px; }
.supplier-install-command { display: block; padding: 16px; overflow-x: auto; border: 1px solid #27272a; border-radius: 12px; background: #18181b; color: #a7f3d0; font: 500 11px/18px var(--mono); white-space: pre; }
.supplier-copy-command { display: inline-flex; width: 100%; height: 36px; align-items: center; justify-content: center; gap: 7px; margin-top: 14px; border: 1px solid #e5e7eb; border-radius: 10px; background: #fff; color: #111827; cursor: pointer; font-size: 12px; font-weight: 600; }
.supplier-copy-command:hover { border-color: #d1d5db; background: #f9fafb; }
.supplier-copy-command.copied { border-color: rgba(167,243,208,.9); color: #047857; background: #ecfdf5; }
.supplier-resources-stack { display: flex; flex-direction: column; gap: 24px; margin-top: -4px; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.supplier-resources-page-header { align-items: flex-start; margin-bottom: -4px; }
.supplier-resources-conclusion { margin: 0 0 4px; }
.supplier-resource-grid { display: grid; grid-template-columns: repeat(2,minmax(0,1fr)); gap: 20px; }
.supplier-resource-card { display: flex; min-width: 0; flex-direction: column; gap: 16px; padding: 24px; }
.supplier-resource-card-header { display: flex; min-width: 0; align-items: flex-start; justify-content: space-between; }
.supplier-resource-heading { min-width: 0; }
.supplier-resource-name-row { display: flex; min-width: 0; align-items: center; gap: 8px; }
.supplier-resource-name-row h2 { min-width: 0; margin: 0; overflow: hidden; color: #030712; font: 700 16px/24px var(--sans); text-overflow: ellipsis; white-space: nowrap; }
.supplier-resource-heading p { margin: 2px 0 0; color: #6b7280; font: 400 12px/16px var(--mono); }
.supplier-resource-status { display: inline-flex; flex: 0 0 auto; align-items: center; padding: 2px 8px; border: 1px solid; border-radius: 99px; font: 600 10px/10px var(--mono); letter-spacing: .05em; text-transform: uppercase; }
.supplier-resource-status-online { border-color: rgba(167,243,208,.8); color: #047857; background: #ecfdf5; }
.supplier-resource-status-degraded { border-color: #fde68a; color: #92400e; background: #fffbeb; }
.supplier-resource-earnings { flex: 0 0 auto; color: #047857; font: 700 14px/20px var(--mono); white-space: nowrap; }
.supplier-resource-specs { display: grid; grid-template-columns: repeat(2,minmax(0,1fr)); gap: 8px; padding: 12px; border: 1px solid #f3f4f6; border-radius: 12px; background: #f9fafb; font: 400 12px/16px var(--mono); }
.supplier-resource-spec { display: flex; min-width: 0; flex-direction: column; gap: 0; }
.supplier-resource-spec-divider { padding-top: 8px; border-top: 1px solid rgba(229,231,235,.6); }
.supplier-resource-spec strong { overflow-wrap: anywhere; color: #111827; font: 600 12px/16px var(--mono); }
.supplier-resource-hardware-value { font-family: var(--sans) !important; }
.supplier-resource-spec-label { color: #9ca3af !important; font: 400 10px/13.3333px var(--mono) !important; }
.supplier-resource-temperature { color: #111827 !important; }
.supplier-resource-temperature-warn { color: #d97706 !important; }
.supplier-resource-utilization { display: flex; flex-direction: column; gap: 4px; }
.supplier-resource-utilization-heading { display: flex; align-items: center; justify-content: space-between; color: #4b5563; font: 500 12px/16px var(--sans); }
.supplier-resource-utilization-heading strong { color: #111827; font: 700 12px/16px var(--mono); }
.supplier-resource-progress { height: 8px; overflow: hidden; border-radius: 99px; background: #f3f4f6; }
.supplier-resource-progress > div { height: 100%; border-radius: inherit; background: #111827; transition: width 200ms ease; }
.supplier-resource-model { display: flex; min-width: 0; align-items: center; gap: 8px; padding: 12px; border: 1px solid rgba(228,228,231,.8); border-radius: 12px; background: #fafafa; color: #27272a; line-height: 16px; }
.supplier-resource-model-copy { min-width: 0; overflow: hidden; color: #18181b; font: 600 12px/16px var(--sans); text-overflow: ellipsis; white-space: nowrap; }
.supplier-resource-card-footer { display: flex; min-width: 0; align-items: center; justify-content: space-between; gap: 12px; padding-top: 8px; }
.supplier-resource-uptime { color: #9ca3af; font: 600 10px/15px var(--mono); }
.supplier-resource-drain { display: inline-flex; width: 40px; height: 28px; align-items: center; justify-content: center; padding: 0 10px; border: 1px solid rgba(229,231,235,.9); border-radius: 8px; color: #4b5563; background: #fff; box-shadow: 0 1px 2px rgba(0,0,0,.03); cursor: pointer; }
.supplier-resource-drain:hover { border-color: #d1d5db; color: #111827; background: #f9fafb; }
.supplier-deployments-stack { display: flex; min-width: 0; flex-direction: column; gap: 24px; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.supplier-deployments-page-header { align-items: stretch; flex-direction: column; gap: 16px; margin-bottom: 0; }
.supplier-deployments-conclusion { margin: 0; }
.supplier-deployments-panel { padding: 24px; }
.supplier-deployments-card-header { display: flex; align-items: center; justify-content: space-between; gap: 16px; }
.supplier-deployments-card-header h2, .supplier-deployments-card-header p { margin: 0; }
.supplier-deployments-card-header h2 { color: #111827; font: 700 16px/24px var(--sans); }
.supplier-deployments-card-header p { margin-top: 2px; color: #6b7280; font: 400 12px/18px var(--sans); }
.supplier-deployments-autopilot { display: inline-flex; flex: 0 0 auto; align-items: center; gap: 8px; padding: 6px 10px; border: 1px solid #a7f3d0; border-radius: 8px; color: #047857; background: #ecfdf5; font: 600 11px/16px var(--mono); }
.supplier-deployments-table-scroll { margin-top: 16px; padding-top: 14px; border-top: 1px solid #f3f4f6; }
.supplier-deployments-table { width: 100%; min-width: 850px; border-collapse: collapse; table-layout: fixed; text-align: left; font: 400 12px/16px var(--mono); }
.supplier-deployments-table th { padding: 0 14px 12px 0; border-bottom: 1px solid #f3f4f6; color: #9ca3af; font: 600 10px/13px var(--mono); letter-spacing: .05em; text-transform: uppercase; white-space: nowrap; }
.supplier-deployments-table th:nth-child(1) { width: 21%; }
.supplier-deployments-table th:nth-child(2) { width: 25%; }
.supplier-deployments-table th:nth-child(3) { width: 19%; }
.supplier-deployments-table th:nth-child(4) { width: 12%; }
.supplier-deployments-table th:nth-child(5) { width: 10%; }
.supplier-deployments-table th:nth-child(6) { width: 13%; padding-right: 0; }
.supplier-deployments-table td { padding: 14px 14px 14px 0; border-bottom: 1px solid #f3f4f6; color: #4b5563; vertical-align: middle; white-space: nowrap; }
.supplier-deployments-table tbody tr:last-child td { border-bottom: 0; }
.supplier-deployments-table tbody tr:hover { background: rgba(249,250,251,.82); }
.supplier-deployments-model { color: #111827 !important; font: 700 12px/16px var(--sans) !important; }
.supplier-deployments-node { color: #374151 !important; font: 400 12px/16px var(--sans) !important; }
.supplier-deployments-throughput, .supplier-deployments-contribution { color: #111827 !important; font-weight: 700 !important; }
.supplier-deployments-contribution { color: #047857 !important; }
.supplier-deployments-status-heading, .supplier-deployments-status-cell { padding-right: 0 !important; text-align: right; }
.supplier-deployments-status-cell .badge-success, .supplier-deployments-status-cell .badge-warning { letter-spacing: 0; text-transform: none; }
.supplier-settlements-stack { display: flex; min-width: 0; flex-direction: column; gap: 24px; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.supplier-settlements-page-header { align-items: flex-start; margin-bottom: -4px; }
.supplier-settlements-page-header .page-heading-copy { min-width: 0; }
.supplier-settlements-payout-action { display: inline-flex; width: 36px; height: 36px; flex: 0 0 auto; align-items: center; justify-content: center; padding: 0; border: 1px solid #27272a; border-radius: 12px; color: #fff; background: #09090b; box-shadow: 0 1px 2px rgba(0,0,0,.12), inset 0 1px rgba(255,255,255,.12); cursor: pointer; }
.supplier-settlements-payout-action:hover { background: #27272a; }
.supplier-settlements-conclusion { margin: 0; }
.supplier-settlements-success { display: flex; min-height: 36px; align-items: center; gap: 10px; padding: 10px 16px; border: 1px solid rgba(167,243,208,.8); border-radius: 12px; color: #047857; background: #ecfdf5; font-size: 12px; font-weight: 600; line-height: 16px; }
.supplier-settlements-success svg { flex: 0 0 auto; }
.supplier-settlements-summary-grid { display: grid; grid-template-columns: repeat(3,minmax(0,1fr)); gap: 20px; }
.supplier-settlements-card { display: flex; min-width: 0; min-height: 120px; flex-direction: column; justify-content: space-between; gap: 16px; padding: 24px; overflow: hidden; border: 1px solid rgba(229,231,235,.8); border-radius: 16px; background: #fff; box-shadow: 0 1px 3px 0 rgba(0,0,0,.02), 0 1px 2px -1px rgba(0,0,0,.02); }
.supplier-settlements-payout-card { border-color: #09090b; color: #fff; background: #09090b; box-shadow: 0 8px 18px rgba(9,9,11,.08); }
.supplier-settlements-payout-value, .supplier-settlements-balance-value { color: inherit; font: 700 28px/34px var(--mono); letter-spacing: 0; white-space: nowrap; }
.supplier-settlements-balance-value { color: #111827; }
.supplier-settlements-card-heading { display: flex; min-width: 0; align-items: center; gap: 10px; color: #111827; }
.supplier-settlements-card-heading svg { flex: 0 0 auto; color: #6b7280; }
.supplier-settlements-card-heading strong { min-width: 0; overflow: hidden; font: 700 14px/20px var(--sans); text-overflow: ellipsis; white-space: nowrap; }
.supplier-settlements-card-footer { display: flex; min-width: 0; align-items: center; justify-content: space-between; gap: 12px; color: #6b7280; font: 400 11px/16px var(--mono); }
.supplier-settlements-payout-card .supplier-settlements-card-footer { color: #d1d5db; }
.supplier-settlements-card-footer > span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.supplier-settlements-card-footer-muted { color: #9ca3af; }
.supplier-settlements-panel { padding: 24px; }
.supplier-settlements-table-scroll { padding-top: 14px; border-top: 1px solid #f3f4f6; }
.supplier-settlements-table { width: 100%; min-width: 900px; border-collapse: collapse; table-layout: fixed; text-align: left; font: 400 12px/16px var(--mono); }
.supplier-settlements-table thead { visibility: hidden; }
.supplier-settlements-table th { padding: 0 14px 12px 0; border-bottom: 1px solid #f3f4f6; color: #9ca3af; font: 600 10px/13px var(--mono); letter-spacing: .05em; text-transform: uppercase; white-space: nowrap; }
.supplier-settlements-table th:nth-child(1) { width: 18%; }
.supplier-settlements-table th:nth-child(2) { width: 14%; }
.supplier-settlements-table th:nth-child(3) { width: 22%; }
.supplier-settlements-table th:nth-child(4) { width: 12%; }
.supplier-settlements-table th:nth-child(5) { width: 12%; }
.supplier-settlements-table th:nth-child(6) { width: 12%; }
.supplier-settlements-table th:nth-child(7) { width: 10%; padding-right: 0; }
.supplier-settlements-table td { padding: 14px 14px 14px 0; border-bottom: 1px solid #f3f4f6; color: #4b5563; vertical-align: middle; white-space: nowrap; }
.supplier-settlements-table tbody tr:last-child td { border-bottom: 0; }
.supplier-settlements-table tbody tr:hover { background: rgba(249,250,251,.82); }
.supplier-settlements-id, .supplier-settlements-amount { color: #111827 !important; font-weight: 700 !important; }
.supplier-settlements-date, .supplier-settlements-tokens { color: #6b7280 !important; }
.supplier-settlements-method { color: #374151 !important; font-family: var(--sans) !important; }
.supplier-settlements-amount { font-family: var(--mono) !important; }
.supplier-settlements-receipt-heading, .supplier-settlements-receipt { padding-right: 0 !important; text-align: right; }
.supplier-settlements-pdf-button { display: inline-flex; align-items: center; justify-content: flex-end; gap: 4px; padding: 0; border: 0; color: #111827; background: transparent; cursor: pointer; font: 600 12px/16px var(--sans); }
.supplier-settlements-pdf-button:hover { color: #4b5563; text-decoration: underline; }
.supplier-settlements-modal { width: min(100%, 512px); padding: 24px; border: 1px solid rgba(229,231,235,.9); border-radius: 16px; background: #fff; box-shadow: 0 24px 60px rgba(17,24,39,.18); }
.supplier-settlements-modal-header { display: flex; min-height: 32px; align-items: center; justify-content: flex-end; }
.supplier-settlements-modal-header h2 { position: absolute; width: 1px; height: 1px; margin: -1px; overflow: hidden; clip: rect(0,0,0,0); white-space: nowrap; }
.supplier-settlements-modal-summary { display: flex; flex-direction: column; gap: 10px; padding: 16px; border: 1px solid #e5e7eb; border-radius: 12px; background: #f9fafb; color: #6b7280; font: 400 12px/16px var(--mono); }
.supplier-settlements-modal-summary > div { display: flex; align-items: center; justify-content: space-between; gap: 16px; }
.supplier-settlements-modal-summary strong { color: #111827; font-weight: 700; text-align: right; }
.supplier-settlements-modal-total { padding-top: 10px; border-top: 1px solid #e5e7eb; }
.supplier-settlements-modal-total strong { color: #047857; font-size: 14px; }
.supplier-settlements-modal-actions { display: flex; align-items: center; justify-content: flex-end; gap: 8px; padding-top: 18px; }
.supplier-drain-modal { width: min(100%, 520px); padding: 24px; border: 1px solid rgba(229,231,235,.9); border-radius: 16px; background: #fff; box-shadow: 0 24px 60px rgba(17,24,39,.18); }
.supplier-drain-notice { display: flex; flex-direction: column; gap: 6px; padding: 12px; border: 1px solid #fde68a; border-radius: 12px; color: #78350f; background: #fffbeb; }
.supplier-drain-notice strong { display: flex; align-items: center; gap: 6px; color: #451a03; font: 700 12px/16px var(--sans); }
.supplier-drain-notice strong svg { color: #d97706; }
.supplier-drain-notice p { margin: 0; color: #92400e; font-size: 11px; line-height: 17px; }
.supplier-drain-actions { display: flex; align-items: center; justify-content: flex-end; gap: 8px; margin-top: 18px; }
.supplier-earnings-stack { display: flex; min-width: 0; flex-direction: column; gap: 24px; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.supplier-earnings-page-header { align-items: stretch; flex-direction: column; gap: 16px; margin-bottom: 0; }
.supplier-earnings-heading-row { display: flex; width: 100%; min-width: 0; align-items: center; justify-content: space-between; gap: 16px; }
.supplier-earnings-export { display: inline-flex; width: 46px; height: 36px; min-height: 36px; flex: 0 0 auto; align-items: center; justify-content: center; border: 1px solid rgba(229,231,235,.9); border-radius: 12px; background: #fff; box-shadow: 0 1px 2px rgba(0,0,0,.03); color: #111827; cursor: pointer; transition: background 150ms,border-color 150ms,transform 100ms; }
.supplier-earnings-export:hover { border-color: #d1d5db; background: #f9fafb; }
.supplier-earnings-export:active { background: #f3f4f6; transform: scale(.98); }
.supplier-earnings-conclusion { margin: 0; }
.supplier-earnings-metrics { gap: 16px; margin-top: 4px; }
.supplier-earnings-metrics .metric-card { min-height: 130px; }
.supplier-earnings-metrics .metric-label-row { visibility: hidden; }
.supplier-earnings-metrics .metric-meta { min-height: 16px; }
.supplier-earnings-panel { padding: 24px; }
.supplier-earnings-table-scroll { padding-top: 14px; }
.supplier-earnings-table { table-layout: fixed; }
.supplier-earnings-table th, .supplier-earnings-table td { padding-right: 18px; }
.supplier-earnings-table th:last-child, .supplier-earnings-table td:last-child { padding-right: 0; }
.supplier-earnings-table th:nth-child(1) { width: 30%; }
.supplier-earnings-table th:nth-child(2) { width: 19%; }
.supplier-earnings-table th:nth-child(3) { width: 25%; }
.supplier-earnings-table th:nth-child(4) { width: 9%; }
.supplier-earnings-table th:nth-child(5) { width: 8%; }
.supplier-earnings-table th:nth-child(6) { width: 9%; }
.supplier-earnings-table th { padding-bottom: 14px; }
table.supplier-earnings-table > thead > tr > th:nth-child(-n+5), table.supplier-earnings-table > tbody > tr > td:nth-child(-n+5) { text-align: left; }
table.supplier-earnings-table > thead > tr > th:nth-child(6), table.supplier-earnings-table > tbody > tr > td:nth-child(6) { text-align: right; }
.supplier-earnings-table td { padding-top: 14px; padding-bottom: 14px; color: #374151; white-space: nowrap; }
.supplier-earnings-table tbody tr { border-bottom: 1px solid #f3f4f6; }
.supplier-earnings-table tbody tr:last-child { border-bottom: 0; }
.supplier-earnings-table tbody tr:hover { background: rgba(249,250,251,.82); }
.supplier-earnings-table .supplier-earnings-hardware-heading { text-align: left; }
.supplier-earnings-node { overflow: hidden; color: #111827 !important; font: 700 12px/16px var(--sans); text-overflow: ellipsis; }
.supplier-earnings-hardware, .supplier-earnings-model { overflow: hidden; color: #374151; font: 400 12px/16px var(--sans); text-overflow: ellipsis; }
.supplier-earnings-number { color: #374151; font: 400 12px/16px var(--mono); font-variant-numeric: tabular-nums; }
.supplier-earnings-share { font-weight: 600; }
.supplier-earnings-value { color: #047857 !important; font: 700 12px/16px var(--mono); font-variant-numeric: tabular-nums; text-align: right; }
.supplier-reliability-stack { display: flex; min-width: 0; flex-direction: column; gap: 24px; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.supplier-reliability-page-header { align-items: stretch; flex-direction: column; gap: 16px; margin-bottom: 0; }
.supplier-reliability-conclusion { margin: 0; }
.supplier-reliability-metrics { gap: 16px; margin-top: 4px; }
.supplier-reliability-metrics .metric-card { min-height: 140px; }
.supplier-reliability-metrics .metric-label { visibility: hidden; }
.supplier-reliability-metrics .metric-label-row { min-height: 16px; }
.supplier-reliability-metrics .metric-meta { min-height: 16px; }
.supplier-reliability-tiers-panel, .supplier-reliability-audit-panel { padding: 48px 24px 24px; }
.supplier-reliability-tier-grid { display: grid; grid-template-columns: repeat(4,minmax(0,1fr)); gap: 16px; }
.supplier-reliability-tier { display: flex; min-width: 0; min-height: 136px; flex-direction: column; gap: 12px; padding: 18px; border: 1px solid #f3f4f6; border-radius: 12px; background: #fafafa; }
.supplier-reliability-tier-current { border-color: #6ee7b7; background: #ecfdf5; box-shadow: 0 0 0 1px rgba(16,185,129,.16); }
.supplier-reliability-tier-header { position: relative; display: flex; min-width: 0; align-items: flex-start; justify-content: space-between; gap: 8px; }
.supplier-reliability-tier-header strong { min-width: 0; overflow: visible; color: #111827; font: 700 13px/18px var(--sans); overflow-wrap: anywhere; white-space: normal; }
.supplier-reliability-tier-eligible .supplier-reliability-tier-header strong { max-width: 64px; overflow: visible; text-overflow: clip; white-space: normal; overflow-wrap: anywhere; }
.supplier-reliability-tier-current .supplier-reliability-tier-header { padding-right: 92px; }
.supplier-reliability-tier-current .supplier-reliability-tier-status, .supplier-reliability-tier-eligible .supplier-reliability-tier-status { position: absolute; top: 0; right: 0; }
.supplier-reliability-tier-status { display: inline-flex; flex: 0 0 auto; max-width: 100%; padding: 4px 8px; overflow: hidden; border-radius: 99px; color: #4b5563; background: #f3f4f6; font: 700 10px/12px var(--mono); letter-spacing: .04em; text-overflow: ellipsis; white-space: nowrap; }
.supplier-reliability-tier-current .supplier-reliability-tier-status { border: 1px solid rgba(167,243,208,.8); color: #047857; background: #d1fae5; }
.supplier-reliability-tier-eligible .supplier-reliability-tier-status { color: #fff; background: #18181b; }
.supplier-reliability-share { display: flex; align-items: baseline; gap: 8px; }
.supplier-reliability-share strong { color: #111827; font: 800 15px/20px var(--mono); }
.supplier-reliability-share span { color: #374151; font: 600 12px/18px var(--mono); }
.supplier-reliability-tier p { min-height: 36px; margin: auto 0 0; color: #6b7280; font: 500 12px/18px var(--sans); }
.supplier-reliability-audit-list { display: flex; flex-direction: column; gap: 14px; }
.supplier-reliability-audit-item { display: flex; min-width: 0; align-items: flex-start; justify-content: space-between; gap: 18px; padding: 18px 16px; border: 1px solid #f3f4f6; border-radius: 12px; background: rgba(249,250,251,.82); }
.supplier-reliability-audit-main { display: flex; min-width: 0; align-items: flex-start; gap: 14px; }
.supplier-reliability-audit-icon { display: inline-flex; width: 32px; height: 32px; flex: 0 0 auto; align-items: center; justify-content: center; border: 1px solid rgba(229,231,235,.9); border-radius: 10px; color: #047857; background: #fff; }
.supplier-reliability-audit-item:nth-child(2) .supplier-reliability-audit-icon { color: #d97706; }
.supplier-reliability-audit-item:nth-child(3) .supplier-reliability-audit-icon { color: #2563eb; }
.supplier-reliability-audit-copy { min-width: 0; }
.supplier-reliability-audit-copy h3 { margin: 0; overflow-wrap: anywhere; color: #111827; font: 700 14px/20px var(--sans); }
.supplier-reliability-audit-copy p { margin: 5px 0 0; color: #4b5563; font: 500 13px/20px var(--sans); }
.supplier-reliability-audit-status { display: inline-flex; flex: 0 0 auto; margin-top: 1px; padding: 5px 9px; border-radius: 99px; color: #4b5563; background: #f3f4f6; font: 700 10px/12px var(--mono); letter-spacing: .04em; white-space: nowrap; }
.supplier-reliability-visually-hidden { position: absolute; width: 1px; height: 1px; margin: -1px; overflow: hidden; clip: rect(0,0,0,0); white-space: nowrap; }
.supplier-settings-stack { display: flex; min-width: 0; flex-direction: column; gap: 20px; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.supplier-settings-page-header { align-items: flex-start; margin-bottom: -4px; }
.supplier-settings-conclusion { margin: 0; }
.supplier-settings-grid { display: grid; grid-template-columns: repeat(2,minmax(0,1fr)); gap: 20px; }
.supplier-settings-card { display: flex; min-width: 0; flex-direction: column; gap: 16px; padding: 24px; }
.supplier-settings-card > svg { flex: 0 0 auto; color: #6b7280; }
.supplier-settings-token-row { display: flex; min-width: 0; min-height: 52px; align-items: center; justify-content: space-between; gap: 12px; padding: 12px; border-radius: 12px; background: #030712; color: #f3f4f6; }
.supplier-settings-token { min-width: 0; overflow: hidden; color: inherit; font: 500 12px/16px var(--mono); text-overflow: ellipsis; white-space: nowrap; }
.supplier-settings-copy { display: inline-flex; height: 28px; min-height: 28px; flex: 0 0 auto; align-items: center; gap: 6px; padding: 0 10px; border: 1px solid rgba(229,231,235,.9); border-radius: 8px; color: #111827; background: #fff; box-shadow: 0 1px 2px rgba(0,0,0,.03); cursor: pointer; font: 600 12px/16px var(--sans); letter-spacing: 0; }
.supplier-settings-copy:hover { border-color: #d1d5db; background: #f9fafb; }
.supplier-settings-copy.copied { color: #047857; background: #ecfdf5; }
.supplier-settings-command { display: flex; min-height: 76px; flex-direction: column; gap: 4px; padding: 12px; overflow-x: auto; border: 1px solid #f3f4f6; border-radius: 12px; background: #f9fafb; color: #6b7280; font: 400 10px/15px var(--mono); white-space: pre-wrap; overflow-wrap: anywhere; }
.supplier-settings-form { display: flex; min-width: 0; flex: 1; flex-direction: column; gap: 16px; }
.supplier-settings-field { display: flex; min-width: 0; flex-direction: column; gap: 6px; }
.supplier-settings-field label { color: #374151; font: 600 12px/16px var(--sans); letter-spacing: 0; }
.supplier-settings-input { width: 100%; height: 40px; min-width: 0; padding: 0 14px; border: 1px solid rgba(229,231,235,.9); border-radius: 12px; outline: 0; color: #111827; background: #fff; box-shadow: 0 1px 2px rgba(0,0,0,.02); font: 400 12px/16px var(--sans); transition: border-color 150ms,box-shadow 150ms; }
.supplier-settings-input:focus { border-color: #111827; box-shadow: 0 0 0 3px rgba(17,24,39,.08); }
.supplier-settings-helper { margin: 0; color: #9ca3af; font: 400 10px/15px var(--mono); }
.supplier-settings-save { display: inline-flex; width: 40px; height: 34px; align-items: center; justify-content: center; align-self: flex-end; padding: 0; border: 1px solid #27272a; border-radius: 11px; color: #fff; background: #09090b; box-shadow: 0 1px 2px rgba(0,0,0,.12), inset 0 1px rgba(255,255,255,.12); cursor: pointer; transition: background 150ms,transform 100ms; }
.supplier-settings-save:hover { background: #27272a; }
.supplier-settings-save:active { transform: scale(.97); }
.supplier-settings-save.saved { border-color: rgba(167,243,208,.9); color: #047857; background: #ecfdf5; }
.supplier-settings-visually-hidden { position: absolute; width: 1px; height: 1px; margin: -1px; overflow: hidden; clip: rect(0,0,0,0); white-space: nowrap; }
.placeholder-panel { display: flex; min-height: calc(100vh - 136px); align-items: center; justify-content: center; flex-direction: column; padding: 48px 24px; color: #6b7280; text-align: center; }
.placeholder-icon { display: inline-flex; width: 48px; height: 48px; align-items: center; justify-content: center; margin-bottom: 18px; border: 1px solid #e5e7eb; border-radius: 14px; background: #fff; color: #4b5563; }
.placeholder-panel h1 { margin: 0; color: #030712; font-size: 24px; }
.placeholder-panel p { max-width: 460px; margin: 8px 0 22px; font-size: 13px; line-height: 1.55; }
.dropdown-scrim { position: fixed; z-index: 15; inset: 0; padding: 0; border: 0; background: transparent; }
.dropdown-menu { position: absolute; z-index: 50; padding: 6px; border: 1px solid rgba(229,231,235,.9); border-radius: 14px; background: #fff; box-shadow: 0 10px 25px -5px rgba(0,0,0,.1); }
.role-menu { top: calc(100% + 6px); right: 0; left: 0; border-radius: 16px; }
.role-menu .dropdown-title { margin: 0 0 4px; padding: 4px 10px; border-bottom: 0; }
.dropdown-title { margin: 0 4px 4px; padding: 5px 6px 7px; border-bottom: 1px solid #f3f4f6; color: #9ca3af; font: 700 10px/15px var(--mono); text-transform: uppercase; }
.role-option, .language-option { display: flex; width: 100%; min-width: 0; align-items: center; gap: 10px; padding: 10px 12px; border: 0; border-radius: 12px; background: #fff; cursor: pointer; text-align: left; }
.role-option { justify-content: space-between; gap: normal; font: 600 12px/16px var(--sans); }
.role-option + .role-option { margin-top: 4px; }
.role-option:hover, .language-option:hover { background: #f3f4f6; }
.role-option.selected, .language-option.selected { color: #fff; background: #030712; }
.role-option.selected { box-shadow: 0 1px 2px rgba(0,0,0,.05); }
.role-option-main { display: flex; min-width: 0; align-items: center; gap: 10px; }
.role-option-dot { flex: 0 1 8px; width: 8px; height: 8px; border-radius: 50%; background: #10b981; box-shadow: 0 0 0 2px transparent; }
.role-option.selected .role-option-dot { box-shadow: 0 0 0 2px rgba(255,255,255,.3); }
.role-option-dot.supplier { background: #6366f1; }
.role-option-dot.admin { background: #f59e0b; }
.role-option-copy { display: flex; min-width: 0; flex-direction: column; }
.role-option-copy strong { display: block; color: inherit; font: 700 12px/16px var(--sans); letter-spacing: -.025em; }
.role-option-copy small { display: block; margin-top: 0; color: #9ca3af; font: 500 10px/1.3333 var(--sans); }
.role-option.selected .role-option-copy small { color: #d1d5db; }
.active-pill { margin-left: 0; padding: 2px 6px; border-radius: 4px; color: #fff; background: rgba(255,255,255,.2); font: 700 10px/1.3333 var(--mono); text-transform: uppercase; }
.language-menu { top: calc(100% + 6px); right: 0; width: 176px; border-radius: 12px; }
.language-option { justify-content: space-between; font-size: 12px; }
.language-option { padding: 6px 10px; border-radius: 8px; }
.language-option-flag { flex: 0 0 auto; font-size: 16px; }
.language-option-copy { display: flex; min-width: 0; flex: 1; flex-direction: column; }
.language-option-copy strong { overflow: hidden; font-size: 12px; text-overflow: ellipsis; white-space: nowrap; }
.language-option-copy small { margin-top: 2px; overflow: hidden; color: #9ca3af; font-size: 10px; text-overflow: ellipsis; white-space: nowrap; }
.selected .language-option-copy small { color: #d1d5db; }
.language-option > svg { flex: 0 0 auto; }
.mobile-menu-button, .sidebar-close, .mobile-scrim { display: none; }
@media (max-width: 1023px) { .topbar { padding: 0 24px; } .page-viewport { padding: 32px; } .metric-grid { grid-template-columns: repeat(2,minmax(0,1fr)); } }
@media (max-width: 1100px) { .global-search { width: auto; flex: 1 1 auto; min-width: 0; } .supplier-earnings-metrics { grid-template-columns: repeat(2,minmax(0,1fr)); } }
@media (max-width: 800px) { .sidebar { position: fixed; inset: 0 auto 0 0; width: 240px; flex-basis: auto; box-shadow: 20px 0 45px rgba(0,0,0,.12); transform: translateX(-105%); transition: transform 220ms ease; } .sidebar.open { transform: translateX(0); } .sidebar-close { position: absolute; z-index: 2; top: 6px; right: 6px; display: inline-flex; border: 1px solid #e5e7eb; background: #fff; } .mobile-scrim { position: fixed; z-index: 25; inset: 0; border: 0; background: rgba(17,24,39,.28); backdrop-filter: blur(2px); } .mobile-menu-button { display: inline-flex; flex: 0 0 auto; } .global-search { max-width: none; } }

.admin-operations-stack { display: flex; flex-direction: column; gap: 0; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.admin-operations-header { margin-bottom: 16px; }
.admin-operations-breaker { flex: 0 0 auto; }
.admin-operations-breaker-state { font-family: var(--mono); font-size: 10px; font-weight: 700; letter-spacing: .06em; }
.admin-operations-conclusion { margin: 0 0 28px; }
.admin-operations-log-panel.panel { padding: 24px; }
.admin-operations-log-header { display: flex; align-items: center; justify-content: space-between; gap: 20px; margin-bottom: 16px; }
.admin-operations-log-header h2 { margin: 0; color: #030712; font-size: 16px; font-weight: 700; line-height: 20px; }
.admin-operations-log-header p { margin: 4px 0 0; color: #6b7280; font-size: 12px; font-weight: 500; line-height: 16px; }
.admin-operations-log-list { display: flex; flex-direction: column; gap: 12px; }
.admin-operations-log-row { display: flex; min-width: 0; align-items: flex-start; justify-content: space-between; gap: 16px; padding: 16px; border: 1px solid #f3f4f6; border-radius: 12px; background: rgba(249,250,251,.82); font-size: 12px; }
.admin-operations-log-copy { min-width: 0; }
.admin-operations-log-heading { display: flex; min-width: 0; align-items: center; gap: 8px; margin-bottom: 6px; }
.admin-operations-log-heading strong { min-width: 0; color: #111827; font-size: 12px; font-weight: 700; line-height: 16px; }
.admin-operations-log-row p { margin: 0 0 4px; color: #4b5563; font-size: 11px; line-height: 1.625; }
.admin-operations-log-row time { flex: 0 0 auto; color: #9ca3af; font: 500 10px/15px var(--mono); white-space: nowrap; }
.admin-operations-log-impact { display: flex; align-items: center; gap: 12px; padding-top: 4px; font: 400 11px/1.3333 var(--mono); }
.admin-operations-log-impact-primary { color: #047857; font-weight: 600; }
.admin-operations-log-impact-separator { color: #9ca3af; }
.admin-operations-log-impact-secondary { color: #6b7280; }

@media (max-width: 639px) { .admin-operations-log-panel.panel { padding: 20px 16px; } .admin-operations-log-row { flex-direction: column; gap: 12px; } .admin-operations-log-heading { align-items: flex-start; flex-wrap: wrap; } .admin-operations-log-impact { align-items: flex-start; flex-wrap: wrap; gap: 6px 12px; } .admin-operations-breaker { align-self: flex-start; } }
@media (max-width: 639px) { .topbar { gap: 10px; } .autopilot { display: none; } .page-header { align-items: flex-start; flex-direction: column; } .page-viewport { padding: 24px; } .page-heading-copy h1 { font-size: 24px; line-height: 1.333333; } .page-heading-copy p { font-size: 14px; } .metric-grid { grid-template-columns: 1fr; gap: 14px; } .metric-card { min-height: 142px; padding: 20px; } .metric-value-row strong { font-size: 24px; } .attention { align-items: stretch; flex-direction: column; } .panel { padding: 24px; } .admin-overview-lower-grid { grid-template-columns: 1fr; gap: 14px; } .admin-overview-events-panel { padding: 20px 16px; } .admin-overview-metrics .metric-card { padding: 20px; } .admin-event-item { flex-direction: column; gap: 12px; } .admin-event-heading { align-items: flex-start; flex-wrap: wrap; } }
@media (max-width: 639px) { .admin-supply-nodes-panel.panel { padding: 24px; } .admin-supply-table { min-width: 900px; } .admin-supply-metrics .metric-card { padding: 20px; } .admin-supply-metrics .metric-subtitle { overflow: visible; } }
@media (max-width: 639px) { .admin-capacity-models-panel.panel { padding: 24px; } .admin-capacity-table { min-width: 900px; } .admin-capacity-metrics .metric-card { padding: 20px; } .admin-capacity-autopilot { align-self: flex-start; } }
@media (max-width: 639px) { .admin-demand-panel.panel { padding: 20px 16px; } .admin-demand-table { min-width: 900px; } .admin-demand-metrics .metric-card { padding: 20px; } }
@media (max-width: 1260px) {
    .admin-models-table { min-width: 0; font-size: 10px; table-layout: fixed; }
    .admin-models-table-head th { padding: 0 4px 8px; font-size: 9px; line-height: 12px; }
    .admin-models-table-head th:nth-child(1) { width: 20%; }
    .admin-models-table-head th:nth-child(2) { width: 19%; }
    .admin-models-table-head th:nth-child(3) { width: 11%; }
    .admin-models-table-head th:nth-child(4) { width: 18%; }
    .admin-models-table-head th:nth-child(5) { width: 9%; }
    .admin-models-table-head th:nth-child(6) { width: 10%; }
    .admin-models-table-head th:nth-child(7) { width: 13%; }
    .admin-models-table td { padding: 12px 4px; white-space: normal; overflow-wrap: anywhere; }
    .admin-models-name { font-size: 10px; line-height: 14px; }
    .admin-models-price, .admin-models-context, .admin-models-latency, .admin-models-availability { white-space: nowrap !important; }
    .admin-models-tier-list { flex-wrap: wrap; gap: 3px; }
    .admin-models-tier-list .tier { padding: 2px 4px; font-size: 8px; }
    .admin-models-status { gap: 4px; font-size: 10px; }
}
@media (max-width: 639px) {
    .admin-models-panel.panel { padding: 20px 16px; }
    .admin-models-table { min-width: 760px; font-size: 10px; }
    .admin-models-table-head th { font-size: 9px; }
}
@media (max-width: 639px) {
    .admin-revenue-header { align-items: stretch; flex-direction: column; gap: 16px; }
    .admin-revenue-header .page-heading-copy { min-width: 0; }
    .admin-revenue-export { align-self: flex-start; flex: 0 0 auto; }
    .admin-revenue-metrics .metric-card { padding: 20px; }
    .admin-revenue-panel.panel { padding: 20px 16px 8px; }
}
@media (max-width: 639px) {
    .admin-settlements-panel.panel { padding: 20px 16px 8px; }
    .admin-settlements-table { min-width: 1080px; }
}
@media (max-width: 639px) {
    .admin-suppliers-panel.panel { padding: 20px 16px 8px; }
    .admin-suppliers-table { min-width: 1050px; }
}
@media (max-width: 639px) { .supplier-page-header-row { align-items: flex-start; } .supplier-page-header .page-heading-copy { min-width: 0; } .supplier-page-actions { flex: 0 0 auto; } .supplier-cluster-alert { padding: 16px; } .supplier-nodes-panel { padding: 20px 16px 8px; } .supplier-node-table { min-width: 820px; } .supplier-install-modal { padding: 20px; } }
@media (max-width: 639px) { .supplier-resource-grid { grid-template-columns: 1fr; gap: 14px; } .supplier-resource-card { padding: 20px; } .supplier-resource-card-header { gap: 10px; } .supplier-resource-name-row { align-items: flex-start; flex-direction: column; gap: 4px; } .supplier-resource-earnings { font-size: 14px; line-height: 20px; } .supplier-drain-modal { padding: 20px; } }
@media (max-width: 639px) { .supplier-deployments-panel { padding: 20px 16px 8px; } .supplier-deployments-card-header { align-items: flex-start; flex-direction: column; } .supplier-deployments-table { min-width: 850px; } }
@media (max-width: 639px) { .supplier-earnings-heading-row { align-items: flex-start; } .supplier-earnings-heading-row .page-heading-copy { min-width: 0; } .supplier-earnings-panel { padding: 20px 16px 8px; } .supplier-earnings-table { min-width: 760px; } }
@media (max-width: 1100px) { .supplier-reliability-tier-grid { grid-template-columns: repeat(2,minmax(0,1fr)); } }
@media (max-width: 639px) { .supplier-reliability-tiers-panel, .supplier-reliability-audit-panel { padding: 32px 16px 16px; } .supplier-reliability-tier-grid { grid-template-columns: 1fr; gap: 12px; } .supplier-reliability-audit-item { align-items: flex-start; flex-direction: column; } .supplier-reliability-audit-status { margin-left: 42px; } }
@media (max-width: 900px) { .supplier-settlements-summary-grid { grid-template-columns: 1fr; } }
@media (max-width: 639px) { .supplier-settings-grid { grid-template-columns: 1fr; gap: 14px; } .supplier-settings-card { padding: 20px; } .supplier-settings-command { min-height: 0; } }
@media (max-width: 639px) { .supplier-settlements-page-header { align-items: flex-start; flex-direction: row; gap: 12px; } .supplier-settlements-page-header .page-heading-copy { min-width: 0; } .supplier-settlements-payout-action { flex: 0 0 auto; } .supplier-settlements-panel { padding: 20px 16px 8px; } .supplier-settlements-modal { padding: 20px; } .supplier-settlements-modal-summary > div { align-items: flex-start; flex-direction: column; gap: 2px; } .supplier-settlements-modal-summary strong { text-align: left; } .supplier-settlements-modal-actions { align-items: stretch; flex-direction: column-reverse; } .supplier-settlements-modal-actions .button { width: 100%; } }
@media (max-width: 600px) { .global-search { width: min(100%, 448px); flex: 1 1 auto; min-width: 0; } .topbar-actions { gap: 4px; } .language-button { width: 34px; padding: 0; justify-content: center; } .language-button > svg, .language-name { display: none; } .topbar-divider, .profile-copy { display: none; } .language-menu { position: fixed; top: 60px; right: 12px; } }
.playground-stack { display: flex; flex-direction: column; gap: 0; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.playground-header h1 { margin: 0; color: #030712; font-size: 28px; font-weight: 800; line-height: 1.333333; letter-spacing: -.025em; }
.playground-header p { margin: 4px 0 0; color: #6b7280; font-size: 14px; font-weight: 500; line-height: 20px; }
.playground-header { margin-bottom: 16px; }
.playground-conclusion { margin: 0 0 28px; }
.playground-grid { display: grid; grid-template-columns: 1fr; align-items: stretch; gap: 24px; }
.playground-controls { display: flex; min-width: 0; flex-direction: column; gap: 16px; }
.playground-settings { display: flex; flex-direction: column; gap: 16px; padding: 20px; border-color: oklch(92.8% .006 264.531 / .8); }
.playground-panel-title { display: flex; align-items: center; gap: 6px; margin: 0; color: #111827; font: 700 12px/16px var(--mono); letter-spacing: .05em; text-transform: uppercase; }
.playground-panel-title svg { color: oklch(37.3% .034 259.733); }
.playground-field { margin-top: 0; }
.playground-field label, .playground-label, .playground-prompt-field label { color: oklch(37.3% .034 259.733); font-size: 12px; font-weight: 600; line-height: 16px; }
.playground-field select { display: block; width: 100%; height: 36px; margin-top: 0; padding: 0 12px; border: 1px solid oklch(92.8% .006 264.531); border-radius: 12px; outline: 0; background: oklch(98.5% .002 247.839); color: oklch(21% .034 264.665); font-size: 12px; font-weight: 500; line-height: 16px; cursor: pointer; }
.playground-field select:focus, .playground-prompt-field textarea:focus { border-color: oklch(21% .034 264.665); background: #fff; box-shadow: 0 0 0 2px oklch(21% .034 264.665 / .1); }
.tier-selector { display: grid; grid-template-columns: repeat(3,minmax(0,1fr)); gap: 6px; margin-top: 0; padding: 4px; border-radius: 12px; background: oklch(96.7% .003 264.542); }
.tier-option { min-width: 0; padding: 6px 0; border: 0; border-radius: 8px; background: transparent; color: oklch(44.6% .03 256.802); font-size: 12px; font-weight: 500; line-height: 16px; cursor: pointer; }
.tier-option:hover { color: oklch(21% .034 264.665); }
.tier-option.active { background: #fff; box-shadow: 0 1px 2px rgba(0,0,0,.05); color: oklch(13% .028 261.692); font-weight: 500; }
.tier-description { min-height: 15px; margin: 6px 0 0; color: #6b7280; font-size: 10px; font-weight: 400; line-height: 15px; }
.playground-parameters { display: flex; flex-direction: column; gap: 12px; margin-top: 0; padding-top: 12px; padding-bottom: 6px; border-top: 1px solid #f3f4f6; }
.range-label { display: flex; align-items: center; justify-content: space-between; gap: 12px; color: #374151; font-size: 12px; font-weight: 600; line-height: 16px; }
.range-label span { flex: 0 0 auto; color: #111827; font: 700 12px/16px var(--mono); }
.playground-parameters input[type="range"] { width: 100%; height: 20px; margin: 0; appearance: none; accent-color: #111827; cursor: pointer; background: transparent; }
.playground-parameters input[type="range"]::-webkit-slider-runnable-track { height: 4px; border-radius: 9999px; background: #e5e7eb; }
.playground-parameters input[type="range"]::-webkit-slider-thumb { width: 16px; height: 16px; margin-top: -6px; appearance: none; border: 0; border-radius: 9999px; background: #111827; box-shadow: 0 1px 3px rgba(0,0,0,.2); }
.playground-parameters input[type="range"]::-moz-range-track { height: 4px; border-radius: 9999px; background: #e5e7eb; }
.playground-parameters input[type="range"]::-moz-range-thumb { width: 16px; height: 16px; border: 0; border-radius: 9999px; background: #111827; box-shadow: 0 1px 3px rgba(0,0,0,.2); }
.playground-parameters input[type="range"] + .range-label { padding-top: 4px; }
.playground-code-panel { display: flex; flex-direction: column; gap: 12px; padding: 16px; border-color: oklch(92.8% .006 264.531 / .8); }
.playground-code-heading { display: flex; align-items: center; justify-content: space-between; gap: 0; }
.playground-code-panel .playground-panel-title { gap: 6px; letter-spacing: normal; text-transform: none; }
.code-tabs { display: flex; flex: 0 1 auto; align-items: center; gap: 4px; padding: 2px; border-radius: 8px; background: oklch(96.7% .003 264.542); }
.code-tab { height: 19px; padding: 2px 8px; border: 0; border-radius: 4px; background: transparent; color: oklch(55.1% .027 264.364); font: 400 10px/15px var(--mono); cursor: pointer; }
.code-tab.active { background: #fff; box-shadow: 0 1px 2px rgba(0,0,0,.05); color: oklch(21% .034 264.665); font-weight: 700; }
.code-block { min-height: 0; max-height: 192px; margin: 0; padding: 14px; overflow: auto; border: 1px solid oklch(27.8% .033 256.848 / .8); border-radius: 16px; background: oklch(21% .034 264.665 / .95); box-shadow: inset 0 2px 4px rgba(0,0,0,.05); color: oklch(96.7% .003 264.542); font: 400 10px/1.625 var(--mono); white-space: pre; }
.code-block code { font: inherit; }
.copy-code-button, .clear-output-button, .run-inference-button { display: inline-flex; align-items: center; justify-content: center; gap: 6px; border: 1px solid transparent; cursor: pointer; font-size: 12px; font-weight: 600; line-height: 16px; transition: background 150ms,border-color 150ms,transform 100ms; }
.copy-code-button:active, .clear-output-button:active, .run-inference-button:active { transform: scale(.98); }
.copy-code-button { width: 100%; height: 28px; padding: 0 10px; border-color: oklch(92.8% .006 264.531 / .9); border-radius: 8px; background: #fff; box-shadow: 0 1px 2px rgba(0,0,0,.03); color: oklch(21% .034 264.665); font-size: 11px; font-weight: 500; line-height: 16.5px; letter-spacing: -.025em; }
.copy-code-button:hover { border-color: #d1d5db; background: #f9fafb; color: #111827; }
.playground-workspace-column { display: flex; min-width: 0; flex-direction: column; gap: 16px; }
.playground-workspace { display: flex; min-height: 500px; flex-direction: column; justify-content: space-between; gap: 0; padding: 24px; border-color: oklch(92.8% .006 264.531 / .8); }
.playground-workspace > :not(:last-child) { margin-bottom: 16px; }
.playground-prompt-field { display: block; }
.playground-prompt-field > :not(:last-child) { margin-bottom: 6px; }
.prompt-label-row { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
.prompt-label-row > span { color: oklch(70.7% .022 261.325); font: 400 10px/15px var(--mono); }
.playground-prompt-field textarea { display: inline-block; width: 100%; min-height: 0; padding: 12px; border: 1px solid oklch(92.8% .006 264.531 / .8); border-radius: 12px; outline: 0; background: oklch(98.5% .002 247.839); color: oklch(21% .034 264.665); font-family: var(--sans); font-size: 12px; font-weight: 400; line-height: 16px; resize: vertical; transition: all 150ms cubic-bezier(.4,0,.2,1); }
.playground-prompt-field:first-child textarea { resize: none; font-family: var(--mono); }
.playground-runbar { display: flex; align-items: center; justify-content: space-between; gap: 0; padding-top: 8px; border-top: 1px solid oklch(96.7% .003 264.542); }
.attestation-copy { display: flex; min-width: 0; align-items: center; gap: 8px; color: oklch(55.1% .027 264.364); font: 400 12px/16px var(--mono); }
.attestation-copy svg { color: oklch(59.6% .145 163.225); }
.run-actions { display: flex; flex: 0 0 auto; align-items: center; gap: 8px; }
.clear-output-button { height: 34px; padding: 0 12px; border: 0; border-radius: 12px; background: transparent; color: oklch(44.6% .03 256.802); font-weight: 500; }
.clear-output-button:hover { background: rgba(243,244,246,.8); color: #030712; }
.run-inference-button { height: 40px; gap: 8px; padding: 0 16px; border-color: oklch(27.4% .006 286.033); border-radius: 12px; background: oklch(14.1% .005 285.823); box-shadow: 0 1px 2px rgba(0,0,0,.12),inset 0 1px rgba(255,255,255,.12); color: #fff; font-size: 13px; font-weight: 600; line-height: 19.5px; letter-spacing: -.025em; }
.run-inference-button svg { fill: currentColor; }
.run-inference-button:hover:not(:disabled) { background: #27272a; }
.run-inference-button:disabled { cursor: wait; opacity: .7; }
.playground-output { display: flex; min-height: 203.725px; flex: 1; flex-direction: column; justify-content: space-between; gap: 12px; margin-top: 16px; padding: 16px; border: 1px solid rgba(229,231,235,.7); border-radius: 12px; background: #f9fafb; }
.output-content { display: flex; flex-direction: column; gap: 8px; }
.output-heading { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding-bottom: 8px; border-bottom: 1px solid rgba(229,231,235,.6); color: #374151; font: 600 10px/13.3333px var(--mono); letter-spacing: normal; text-transform: uppercase; }
.output-running { display: inline-flex; align-items: center; gap: 6px; color: #059669; font-size: 10px; letter-spacing: 0; text-transform: none; }
.output-running i { width: 7px; height: 7px; border-radius: 50%; background: #10b981; animation: output-pulse 1s ease-in-out infinite; }
@keyframes output-pulse { 50% { opacity: .35; transform: scale(.75); } }
.output-text { min-height: 140px; color: #111827; font: 400 12px/1.625 var(--mono); white-space: pre-wrap; overflow-wrap: anywhere; }
.empty-output { color: #9ca3af; font-style: italic; }
.inference-stats { display: grid; grid-template-columns: repeat(4,minmax(0,1fr)); gap: 8px; padding-top: 12px; border-top: 1px solid rgba(229,231,235,.8); color: #4b5563; font: 400 11px/16px var(--mono); }
.inference-stat { min-width: 0; padding: 8px; border: 1px solid rgba(229,231,235,.6); border-radius: 8px; background: #fff; }
.inference-stat span { display: block; overflow: hidden; color: #9ca3af; font: 400 9px/13px var(--mono); text-overflow: ellipsis; white-space: nowrap; }
.inference-stat strong { display: block; margin-top: 2px; overflow: hidden; color: #111827; font: 700 11px/15px var(--mono); text-overflow: ellipsis; white-space: nowrap; }
.inference-stat.cost strong { color: #047857; }
.marketplace-stack { display: flex; flex-direction: column; gap: 24px; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.marketplace-page-header { margin-bottom: -8px; }
.marketplace-conclusion { margin: 0 0 4px; }
.marketplace-toolbar { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
.marketplace-categories { display: flex; min-width: 0; align-items: center; gap: 6px; overflow-x: auto; scrollbar-width: none; }
.marketplace-categories::-webkit-scrollbar { display: none; }
.marketplace-category { flex: 0 0 auto; padding: 6px 12px; border: 1px solid rgba(229,231,235,.8); border-radius: 12px; background: #fff; color: oklch(44.6% .03 256.802); font-family: var(--sans); font-size: 12px; font-weight: 500; line-height: 16px; white-space: nowrap; cursor: pointer; transition: background 150ms,border-color 150ms,color 150ms,transform 100ms; }
.marketplace-category:hover { border-color: #d1d5db; background: #f3f4f6; color: #111827; }
.marketplace-category:active { transform: scale(.98); }
.marketplace-category.active { border-width: 0; background: oklch(21% .034 264.665); box-shadow: 0 1px 2px rgba(0,0,0,.05); color: #fff; font-weight: 500; }
.marketplace-search { position: relative; display: block; width: 288px; height: 38px; flex: 0 1 288px; min-width: 0; color: #9ca3af; }
.marketplace-search > svg { position: absolute; z-index: 1; top: 50%; left: 14px; pointer-events: none; transform: translateY(-50%); }
.marketplace-search input { width: 100%; height: 38px; min-width: 0; padding: 0 14px 0 38px; border: 1px solid rgba(229,231,235,.8); border-radius: 12px; outline: 0; background: rgba(249,250,251,.9); color: oklch(21% .034 264.665); font-family: var(--sans); font-size: 12px; font-weight: 400; line-height: 16px; transition: background 150ms,border-color 150ms,box-shadow 150ms; }
.marketplace-search input:hover { background: rgba(243,244,246,.7); }
.marketplace-search input:focus { border-color: oklch(21% .034 264.665); background: #fff; box-shadow: 0 0 0 2px rgba(17,24,39,.1); }
.marketplace-search input::placeholder { color: #9ca3af; }
.marketplace-search input::-webkit-search-cancel-button { cursor: pointer; }
.marketplace-grid { display: grid; grid-template-columns: repeat(3,minmax(0,1fr)); gap: 20px; align-items: stretch; }
.marketplace-card { display: flex; min-width: 0; min-height: 310px; flex-direction: column; justify-content: space-between; gap: 16px; padding: 20px; border-color: rgba(229,231,235,.8); transition: border-color 160ms,box-shadow 160ms,transform 160ms; }
.marketplace-card:hover { border-color: #d1d5db; box-shadow: 0 6px 20px rgba(0,0,0,.04); transform: translateY(-2px); }
.marketplace-card-main { display: flex; min-width: 0; flex-direction: column; gap: 12px; }
.marketplace-card-meta { display: flex; min-width: 0; min-height: 16.5px; align-items: center; justify-content: space-between; gap: 10px; }
.marketplace-family { overflow: hidden; color: #6b7280; font: 600 11px/16px var(--mono); letter-spacing: .05em; text-overflow: ellipsis; text-transform: uppercase; white-space: nowrap; }
.marketplace-card-meta .status { min-width: 0; flex: 0 1 auto; }
.marketplace-card-meta .status-label { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.marketplace-card-heading h2 { width: 103.1%; margin: 0; overflow-wrap: anywhere; color: #030712; font-size: 16px; font-weight: 700; line-height: 24px; letter-spacing: 0; transform: scaleX(.97); transform-origin: left center; }
.marketplace-card-heading p { display: -webkit-box; min-height: 39px; margin: 4px 0 0; overflow: hidden; -webkit-box-orient: vertical; -webkit-line-clamp: 2; color: #4b5563; font-size: 12px; line-height: 19px; }
.marketplace-price-box { display: flex; min-width: 0; align-items: center; justify-content: space-between; padding: 14px; border: 1px solid rgba(243,244,246,.9); border-radius: 16px; background: rgba(249,250,251,.9); box-shadow: 0 1px 2px rgba(0,0,0,.01); font: 400 12px/16px var(--mono); }
.marketplace-price-copy, .marketplace-context-copy { display: block; }
.marketplace-context-copy { flex: 0 1 auto; align-items: flex-end; padding-left: 12px; border-left: 1px solid rgba(229,231,235,.7); text-align: right; }
.marketplace-eyebrow { display: block; color: #9ca3af; font: 700 10px/1.3333 var(--mono); letter-spacing: .05em; text-transform: uppercase; }
.marketplace-price-values { display: block; padding-top: 2px; white-space: nowrap; }
.marketplace-price-values strong { display: inline; color: #030712; font: 800 14px/20px var(--mono); white-space: nowrap; }
.marketplace-context-copy > strong { display: block; padding-top: 2px; color: #030712; font: 800 14px/20px var(--mono); }
.marketplace-price-values span { padding: 0 4px; color: #9ca3af; font-weight: 400; }
.marketplace-price-copy small, .marketplace-context-copy small { display: block; margin-top: 2px; color: #9ca3af; font: 500 9px/12px var(--sans); }
.marketplace-context-copy small { color: #059669; font-family: var(--mono); font-weight: 700; white-space: normal; }
.marketplace-latency-value { white-space: nowrap; }
.marketplace-tier-row { display: flex; min-height: 19.6px; min-width: 0; flex-wrap: nowrap; align-items: center; gap: 6px; overflow: visible; padding-top: 4px; }
.marketplace-tier-row .marketplace-eyebrow { margin-right: 0; font-weight: 400; letter-spacing: 0; }
.marketplace-tier-row .tier, .marketplace-tier-row .badge-success, .marketplace-tier-row .badge-neutral, .marketplace-tier-row .badge-brand, .marketplace-tier-row .badge-accent { font-size: 10px; line-height: 10px; }
.marketplace-card-actions { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding-top: 12px; border-top: 1px solid #f3f4f6; }
.marketplace-details-button { min-width: 0; padding: 5px 0; border: 0; background: transparent; color: #4b5563; font-size: 12px; font-weight: 500; line-height: 16px; cursor: pointer; text-align: left; }
.marketplace-details-button:hover { color: #030712; text-decoration: underline; }
.marketplace-playground-link { height: 34px; min-height: 34px; flex: 0 0 auto; padding: 0 12px; font-size: 12px; line-height: 16px; }
.marketplace-empty { display: flex; min-height: 260px; align-items: center; justify-content: center; flex-direction: column; gap: 10px; border: 1px dashed #d1d5db; border-radius: 16px; background: rgba(255,255,255,.7); color: #9ca3af; text-align: center; }
.marketplace-empty strong { color: #4b5563; font-size: 13px; font-weight: 600; }
.marketplace-drawer-backdrop { position: fixed; z-index: 60; inset: 0; background: rgba(3,7,18,.25); backdrop-filter: blur(2px); animation: marketplace-fade-in 180ms ease-out both; }
.marketplace-drawer { position: fixed; z-index: 65; top: 0; right: 0; bottom: 0; display: flex; width: min(576px,100vw); flex-direction: column; border-left: 1px solid rgba(229,231,235,.9); background: #fff; box-shadow: -20px 0 50px rgba(0,0,0,.1); animation: marketplace-slide-in 220ms ease-out both; }
.marketplace-drawer-header { display: flex; flex: 0 0 auto; min-width: 0; align-items: center; justify-content: space-between; gap: 16px; padding: 18px 24px; border-bottom: 1px solid #f3f4f6; }
.marketplace-drawer-header > div { min-width: 0; }
.marketplace-drawer-header h2 { margin: 0; overflow-wrap: anywhere; color: #030712; font-size: 16px; line-height: 22px; }
.marketplace-drawer-header p { margin: 2px 0 0; color: #6b7280; font-size: 12px; font-weight: 500; line-height: 17px; }
.marketplace-drawer-close { flex: 0 0 auto; background: #fff; color: #9ca3af; }
.marketplace-drawer-body { display: flex; min-height: 0; flex: 1 1 auto; flex-direction: column; gap: 24px; padding: 24px; overflow-y: auto; overscroll-behavior: contain; }
.marketplace-drawer-section h3 { margin: 0; color: #111827; font: 700 12px/16px var(--mono); letter-spacing: .05em; text-transform: uppercase; }
.marketplace-drawer-section > p { margin: 8px 0 0; color: #374151; font-size: 12px; line-height: 19px; }
.marketplace-direct-rate { padding: 16px; border: 1px solid rgba(229,231,235,.75); border-radius: 12px; background: #f9fafb; }
.marketplace-direct-rate-header { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
.marketplace-direct-rate-header > strong { color: #111827; font: 700 12px/16px var(--mono); }
.marketplace-direct-rate-grid { display: grid; grid-template-columns: repeat(2,minmax(0,1fr)); gap: 12px; padding-top: 10px; }
.marketplace-direct-rate-grid > div { display: flex; min-width: 0; flex-direction: column; }
.marketplace-direct-rate-grid span { color: #6b7280; font: 500 11px/16px var(--mono); }
.marketplace-direct-rate-grid strong { margin-top: 1px; color: #030712; font: 700 16px/22px var(--mono); }
.marketplace-direct-rate-grid small { color: #9ca3af; font: 500 10px/14px var(--mono); }
.marketplace-benchmarks { display: grid; grid-template-columns: repeat(3,minmax(0,1fr)); gap: 8px; margin-top: 8px; }
.marketplace-benchmark { min-width: 0; padding: 12px 8px; border: 1px solid #f3f4f6; border-radius: 12px; background: #f9fafb; text-align: center; }
.marketplace-benchmark span { display: block; overflow-wrap: anywhere; color: #6b7280; font: 500 10px/14px var(--mono); }
.marketplace-benchmark strong { display: block; margin-top: 4px; overflow-wrap: anywhere; color: #111827; font: 700 13px/18px var(--mono); }
.marketplace-recommendation { padding: 14px; border: 1px solid #e5e7eb; border-radius: 12px; background: #fafafa; color: #3f3f46 !important; font-weight: 500; }
.marketplace-slo-section { padding-top: 12px; border-top: 1px solid #e5e7eb; }
.marketplace-slo-toggle { display: flex; width: 100%; min-height: 34px; align-items: center; justify-content: space-between; gap: 12px; padding: 7px 0; border: 0; background: transparent; color: #1f2937; cursor: pointer; }
.marketplace-slo-label { display: flex; min-width: 0; align-items: center; gap: 6px; font: 700 12px/16px var(--mono); text-align: left; }
.marketplace-slo-label svg { flex: 0 0 auto; color: #6b7280; }
.marketplace-slo-toggle[aria-expanded="true"] > svg { transform: rotate(180deg); }
.marketplace-slo-data { display: flex; flex-direction: column; gap: 0; margin-top: 10px; padding: 16px; border-radius: 12px; background: #f9fafb; font: 500 11px/16px var(--mono); }
.marketplace-slo-data > div { display: flex; align-items: flex-start; justify-content: space-between; gap: 18px; padding: 9px 0; border-bottom: 1px solid rgba(229,231,235,.7); }
.marketplace-slo-data > div:first-child { padding-top: 0; }
.marketplace-slo-data > div:last-child { padding-bottom: 0; border-bottom: 0; }
.marketplace-slo-data span { color: #6b7280; }
.marketplace-slo-data strong { color: #111827; text-align: right; overflow-wrap: anywhere; }
.marketplace-slo-data > div:nth-child(3) strong { color: #047857; }
.marketplace-drawer-footer { margin-top: auto; padding-top: 16px; border-top: 1px solid #f3f4f6; }
.marketplace-drawer-cta { width: 100%; min-height: 40px; justify-content: center; }
@keyframes marketplace-fade-in { from { opacity: 0; } }
@keyframes marketplace-slide-in { from { transform: translateX(100%); } }
@media (max-width: 1023px) { .marketplace-grid { grid-template-columns: repeat(2,minmax(0,1fr)); } }
@media (max-width: 767px) { .marketplace-grid { grid-template-columns: 1fr; gap: 14px; } .marketplace-card { min-height: 0; } }
@media (max-width: 639px) { .marketplace-stack { gap: 18px; } .marketplace-page-header { margin-bottom: 0; } .marketplace-conclusion { margin-bottom: 0; } .marketplace-toolbar { align-items: center; flex-direction: column; } .marketplace-categories { width: 100%; } .marketplace-search { width: 100%; flex-basis: auto; } .marketplace-card { padding: 18px; } .marketplace-card-actions { align-items: stretch; flex-direction: column; } .marketplace-details-button { min-height: 32px; text-align: center; } .marketplace-playground-link { width: 100%; justify-content: center; } .marketplace-drawer-header, .marketplace-drawer-body { padding-right: 18px; padding-left: 18px; } }
@media (max-width: 420px) { .marketplace-price-box { flex-direction: column; } .marketplace-context-copy { align-items: flex-start; padding-top: 10px; padding-left: 0; border-top: 1px solid rgba(229,231,235,.7); border-left: 0; text-align: left; } .marketplace-benchmarks { grid-template-columns: 1fr; } .marketplace-drawer-header { align-items: flex-start; } .marketplace-slo-data > div { flex-direction: column; gap: 3px; } .marketplace-slo-data strong { text-align: left; } }
@media (min-width: 1024px) { .playground-grid { grid-template-columns: repeat(12,minmax(0,1fr)); } .playground-controls { grid-column: span 4 / span 4; } .playground-workspace-column { grid-column: span 8 / span 8; } }
@media (max-width: 800px) { .playground-workspace-column { grid-column: auto; } .playground-workspace { min-height: 0; } }
@media (max-width: 639px) { .playground-stack { gap: 18px; } .playground-header h1 { font-size: 24px; } .playground-controls { display: flex; } .playground-settings, .playground-code-panel, .playground-workspace { padding: 18px; } .playground-runbar { align-items: flex-start; flex-direction: column; } .run-actions { width: 100%; justify-content: flex-end; } .attestation-copy { font-size: 10px; } .inference-stats { grid-template-columns: repeat(2,minmax(0,1fr)); } }
@media (max-width: 420px) { .run-actions { justify-content: space-between; } .clear-output-button { padding: 0 4px; } .run-inference-button { flex: 1; padding: 0 9px; } }
.api-keys-stack { display: flex; min-width: 0; flex-direction: column; gap: 24px; }
.api-keys-header-block { display: flex; min-width: 0; flex-direction: column; gap: 16px; margin-bottom: 4px; }
.api-keys-page-header { gap: 16px; margin-bottom: 0; }
.api-keys-page-header h1 { color: oklch(13% .028 261.692); }
.api-keys-page-header .page-heading-copy p { color: oklch(55.1% .027 264.364); }
.api-keys-conclusion { margin: 0; }
.api-keys-create-button { display: inline-flex; height: 34px; min-height: 34px; align-items: center; justify-content: center; gap: 6px; padding: 0 12px; border: 1px solid #27272a; border-radius: 12px; background: #09090b; box-shadow: 0 1px 2px rgba(0,0,0,.12),inset 0 1px rgba(255,255,255,.12); color: #fff; cursor: pointer; font-size: 12px; font-weight: 500; line-height: 16px; letter-spacing: -.025em; white-space: nowrap; transition: all 150ms; }
.api-keys-create-button:hover { background: #09090b; }
.api-keys-create-button:active { background: #000; transform: scale(.98); }
.api-keys-panel { padding: 24px; overflow: hidden; border: 1px solid oklch(92.8% .006 264.531 / .8); border-radius: 16px; background: #fff; box-shadow: 0 1px 3px 0 rgba(0,0,0,.02),0 1px 2px -1px rgba(0,0,0,.02); transition: all 200ms; }
.api-keys-panel .section-header { gap: 0; margin-bottom: 16px; }
.api-keys-panel .section-header h2 { color: oklch(13% .028 261.692); }
.api-keys-panel .section-header p { margin-top: 0; color: oklch(55.1% .027 264.364); font-weight: 400; }
.api-keys-count { flex: 0 0 auto; color: oklch(70.7% .022 261.325); font: 400 12px/16px var(--mono); white-space: nowrap; }
.api-keys-count strong { color: inherit; font-weight: inherit; }
.api-keys-table-scroll { width: 100%; overflow-x: auto; overscroll-behavior-x: contain; }
.api-keys-table { width: 100%; border-collapse: collapse; text-align: left; font-size: 12px; line-height: 1.333333; }
.api-keys-table thead tr, .api-keys-table tbody tr { border-bottom: 1px solid oklch(96.7% .003 264.542); }
.api-keys-table tbody tr:last-child { border-bottom: 0; }
.api-keys-table th { padding: 0 0 12px; color: oklch(70.7% .022 261.325); font: 600 10px/1.333333 var(--mono); letter-spacing: 0; text-transform: uppercase; }
.api-keys-table td { padding: 14px 0; }
.api-keys-table tbody tr { transition: background 150ms; }
.api-keys-table tbody tr:hover { background: oklch(98.5% .002 247.839 / .7); }
.api-key-name { line-height: 16px; }
.api-key-name-label { display: block; color: oklch(21% .034 264.665); font-size: 12px; font-weight: 600; line-height: 16px; }
.api-key-name-created { display: block; color: oklch(70.7% .022 261.325); font: 500 10px/1.333333 var(--mono); }
.api-key-secret { color: oklch(44.6% .03 256.802); font: 400 12px/16px var(--mono); }
.api-key-rate { color: oklch(37.3% .034 259.733); font: 400 12px/16px var(--mono); }
.api-key-last-used { color: oklch(55.1% .027 264.364); font: 400 12px/16px var(--mono); }
.api-key-spend strong { display: block; color: oklch(21% .034 264.665); font: 600 12px/16px var(--mono); }
.api-key-progress { display: block; width: 96px; height: 6px; margin-top: 4px; overflow: hidden; border-radius: 9999px; background: oklch(96.7% .003 264.542); }
.api-key-progress span { display: block; height: 100%; border-radius: inherit; background: oklch(21% .034 264.665); }
.api-keys-panel .badge-success { border-color: oklch(90.5% .093 164.15 / .8); color: oklch(43.2% .095 166.913); background: oklch(97.9% .021 166.113); }
.api-keys-panel .badge-error { border-color: oklch(89.2% .058 10.001 / .8); color: oklch(45.5% .188 13.697); background: oklch(96.9% .015 12.422); }
.api-key-revoke { padding: 0; border: 0; background: transparent; color: oklch(58.6% .253 17.585); cursor: pointer; font: 500 12px/16px var(--mono); }
.api-key-revoke:hover { color: oklch(45.5% .188 13.697); text-decoration: underline; }
.api-keys-empty { display: flex; min-height: 250px; align-items: center; justify-content: center; flex-direction: column; gap: 8px; padding: 32px; border: 1px dashed #d1d5db; border-radius: 12px; background: #fafafa; text-align: center; }
.api-keys-empty-icon { display: inline-flex; width: 42px; height: 42px; align-items: center; justify-content: center; margin-bottom: 4px; border: 1px solid #e5e7eb; border-radius: 12px; background: #fff; color: #6b7280; }
.api-keys-empty h3 { margin: 0; color: #111827; font-size: 14px; line-height: 20px; }
.api-keys-empty p { margin: 0 0 8px; color: #6b7280; font-size: 12px; line-height: 18px; }
.api-key-modal-layer { position: fixed; z-index: 80; inset: 0; display: flex; align-items: center; justify-content: center; padding: 16px; overflow-y: auto; }
.api-key-modal-backdrop { position: fixed; z-index: 0; inset: 0; padding: 0; border: 0; outline: 0; background: rgba(3,7,18,.3); backdrop-filter: blur(12px); cursor: default; animation: api-key-fade-in 150ms ease-out both; }
.api-key-modal-backdrop:focus-visible { outline: 0; }
.api-key-modal { position: relative; z-index: 1; width: min(512px,100%); margin: 32px auto; overflow: hidden; border: 1px solid #e5e7eb; border-radius: 16px; background: #fff; box-shadow: 0 25px 50px -12px rgba(0,0,0,.15); animation: api-key-modal-in 180ms cubic-bezier(.2,.8,.2,1) both; }
.api-key-modal-header { display: flex; min-width: 0; align-items: center; justify-content: space-between; gap: 20px; padding: 18px 24px; border-bottom: 1px solid #f3f4f6; }
.api-key-modal-header > div { min-width: 0; }
.api-key-modal-header h2 { margin: 0; color: #030712; font-size: 16px; font-weight: 700; line-height: 24px; }
.api-key-modal-header p { margin: 2px 0 0; color: #6b7280; font-size: 12px; font-weight: 500; line-height: 16px; }
.api-key-modal-close { width: 28px; height: 28px; flex: 0 0 auto; padding: 6px; border-radius: 8px; color: #9ca3af; }
.api-key-modal-close:hover { color: #1f2937; background: #f3f4f6; }
.api-key-modal-body { display: flex; flex-direction: column; gap: 16px; padding: 24px; }
.api-key-field { display: flex; min-width: 0; flex-direction: column; gap: 6px; }
.api-key-field label { color: #374151; font-size: 12px; font-weight: 600; line-height: 16px; }
.api-key-field input { width: 100%; height: 38px; padding: 0 14px; border: 1px solid rgba(229,231,235,.9); border-radius: 12px; outline: 0; background: #fff; box-shadow: 0 1px 2px rgba(0,0,0,.02); color: #111827; font-size: 12px; transition: border-color 150ms,box-shadow 150ms; }
.api-key-field input::placeholder { color: #9ca3af; }
.api-key-field input:focus { border-color: #111827; box-shadow: 0 0 0 2px rgba(17,24,39,.1); }
.api-key-field-error { min-height: 16px; margin: 0; color: #be123c; font-size: 11px; font-weight: 500; line-height: 16px; }
.api-key-form-grid { display: grid; grid-template-columns: repeat(2,minmax(0,1fr)); gap: 12px; }
.api-key-modal-actions { display: flex; align-items: center; justify-content: flex-end; gap: 8px; padding-top: 12px; border-top: 1px solid #f3f4f6; }
.api-key-action-button { display: inline-flex; height: 34px; align-items: center; justify-content: center; gap: 6px; padding: 0 12px; border: 1px solid rgba(229,231,235,.9); border-radius: 12px; cursor: pointer; font-size: 12px; font-weight: 500; line-height: 16px; letter-spacing: -.025em; white-space: nowrap; transition: all 150ms; }
.api-key-action-button.secondary { background: #fff; box-shadow: 0 1px 2px rgba(0,0,0,.03); color: #111827; }
.api-key-action-button.secondary:hover { border-color: #d1d5db; background: #f9fafb; }
.api-key-action-button.primary { border-color: #27272a; background: #09090b; box-shadow: 0 1px 2px rgba(0,0,0,.12),inset 0 1px rgba(255,255,255,.12); color: #fff; }
.api-key-action-button:active { transform: scale(.98); }
.api-key-action-button.primary:hover { background: #09090b; }
.api-key-action-button.primary:active { background: #000; }
.api-key-warning { display: flex; align-items: flex-start; gap: 8px; padding: 12px; border: 1px solid #fde68a; border-radius: 12px; background: #fffbeb; color: #78350f; font-size: 12px; line-height: 16px; }
.api-key-warning svg { flex: 0 0 auto; margin-top: 2px; color: #d97706; }
.api-key-warning p { margin: 0; }
.api-key-secret-result { display: flex; min-width: 0; align-items: center; justify-content: space-between; padding: 12px; border-radius: 12px; background: #030712; color: #34d399; font-family: var(--mono); }
.api-key-secret-result code { min-width: 0; padding-right: 8px; overflow: hidden; font: 400 12px/16px var(--mono); text-overflow: ellipsis; white-space: nowrap; }
.api-key-copy-button { display: inline-flex; height: 28px; flex: 0 0 auto; align-items: center; justify-content: center; gap: 6px; padding: 0 10px; border: 1px solid rgba(229,231,235,.9); border-radius: 8px; background: #fff; box-shadow: 0 1px 2px rgba(0,0,0,.03); color: #111827; cursor: pointer; font-size: 12px; font-weight: 500; line-height: 16px; letter-spacing: -.025em; transition: all 150ms; }
.api-key-copy-button:hover { border-color: #d1d5db; background: #f9fafb; }
.api-key-copy-button:active { background: #f3f4f6; transform: scale(.98); }
.api-key-copy-button.copied svg { color: #059669; }
.api-key-result-actions { display: flex; justify-content: flex-end; padding-top: 8px; }
.api-keys-create-button:focus-visible, .api-key-action-button.primary:focus-visible { outline: 0; box-shadow: 0 0 0 1px #fff, 0 0 0 3px rgba(9,9,11,.2), 0 1px 2px rgba(0,0,0,.12), inset 0 1px rgba(255,255,255,.12); }
.api-key-action-button.secondary:focus-visible, .api-key-copy-button:focus-visible { outline: 0; box-shadow: 0 0 0 1px #fff, 0 0 0 3px rgba(9,9,11,.2), 0 1px 2px rgba(0,0,0,.03); }
@keyframes api-key-fade-in { from { opacity: 0; } }
@keyframes api-key-modal-in { from { opacity: 0; transform: translateY(10px) scale(.95); } }
@media (max-width: 639px) { .api-keys-stack { gap: 24px; } .api-keys-page-header { align-items: stretch; } .api-key-modal-header, .api-key-modal-body { padding-right: 18px; padding-left: 18px; } }
@media (max-width: 420px) { .api-key-form-grid { grid-template-columns: 1fr; } .api-key-modal-actions { align-items: stretch; flex-direction: column-reverse; } .api-key-action-button { width: 100%; } .api-key-secret-result { align-items: stretch; flex-direction: column; gap: 12px; } .api-key-secret-result code { overflow-wrap: anywhere; text-overflow: initial; white-space: normal; } .api-key-copy-button { width: 100%; } }
.usage-stack { display: flex; min-width: 0; flex-direction: column; gap: 24px; animation: page-in 300ms ease-out both; }
.usage-page-header { display: flex; min-width: 0; flex-direction: column; gap: 16px; margin-bottom: 4px; }
.usage-header { display: flex; min-width: 0; align-items: center; justify-content: space-between; gap: 16px; }
.usage-header h1 { margin: 0; color: oklch(.13 .028 261.692); font-size: 28px; font-weight: 800; line-height: 1.333333; letter-spacing: -.025em; }
.usage-header p { margin: 4px 0 0; color: oklch(.551 .027 264.364); font-size: 14px; font-weight: 500; line-height: 20px; }
.usage-toolbar { display: flex; min-width: 0; align-items: center; gap: 8px; }
.usage-periods { display: inline-flex; min-width: 0; align-items: center; gap: 0; padding: 2px; border: 1px solid oklch(.928 .006 264.531); border-radius: 12px; background: #fff; }
.usage-period { display: inline-flex; align-items: center; justify-content: center; padding: 4px 12px; border: 0; border-radius: 8px; background: transparent; color: oklch(.446 .03 256.802); cursor: pointer; font: 500 12px/16px var(--mono); text-transform: uppercase; transition: color 150ms,background 150ms; }
.usage-period:hover { color: oklch(.21 .034 264.665); }
.usage-period.active, .usage-period.selected, .usage-period[aria-pressed="true"] { background: oklch(.21 .034 264.665); color: #fff; font-weight: 700; }
.usage-export { display: inline-flex; height: 34px; min-height: 34px; flex: 0 0 auto; align-items: center; justify-content: center; gap: 6px; padding: 0 12px; border: 1px solid oklch(.928 .006 264.531 / .9); border-radius: 12px; background: #fff; box-shadow: 0 1px 2px rgba(0,0,0,.03); color: oklch(.21 .034 264.665); cursor: pointer; font-size: 12px; font-weight: 500; line-height: 16px; letter-spacing: -.025em; white-space: nowrap; transition: background 150ms,border-color 150ms,transform 100ms; }
.usage-export:hover { border-color: oklch(.872 .01 258.338); background: oklch(.985 .002 247.839); }
.usage-export:active { background: oklch(.967 .003 264.542); transform: scale(.98); }
.usage-export svg { flex: 0 0 auto; color: oklch(.551 .027 264.364); }
.usage-conclusion { display: flex; min-width: 0; align-items: center; gap: 12px; padding: 10px 16px; border: 1px solid oklch(.905 .093 164.15 / .8); border-radius: 12px; color: oklch(.378 .077 168.94); background: oklch(.979 .021 166.113 / .7); box-shadow: 0 1px 2px rgba(0,0,0,.01); font-size: 12px; font-weight: 500; line-height: 16px; transition: all 150ms; }
.usage-conclusion svg { flex: 0 0 auto; color: oklch(.596 .145 163.225); }
.usage-conclusion p, .usage-conclusion span { margin: 0; }
.usage-conclusion span { line-height: 1.375; }
.usage-metrics { display: grid; grid-template-columns: repeat(4,minmax(0,1fr)); gap: 16px; }
.usage-metrics .metric-card { min-width: 0; }
.usage-panel { display: flex; min-width: 0; flex-direction: column; gap: 16px; padding: 24px; overflow: hidden; border: 1px solid oklch(.928 .006 264.531 / .8); border-radius: 16px; background: #fff; box-shadow: 0 1px 3px 0 rgba(0,0,0,.02),0 1px 2px -1px rgba(0,0,0,.02); transition: all 200ms; }
.usage-panel + .usage-panel { margin-top: 0; }
.usage-panel-header { display: flex; min-width: 0; align-items: center; justify-content: space-between; }
.usage-panel-header > div { min-width: 0; }
.usage-panel-header h3, .usage-panel-header p { margin: 0; }
.usage-panel > h2, .usage-panel > h3, .usage-panel .section-header { margin-top: 0; }
.usage-panel > h2, .usage-panel > h3 { margin-bottom: 20px; color: #030712; font-size: 16px; font-weight: 700; line-height: 22px; }
.usage-distribution { display: flex; min-width: 0; flex-direction: column; gap: 12px; padding-top: 8px; }
.usage-distribution-row { display: flex; min-width: 0; flex-direction: column; gap: 4px; }
.usage-distribution-meta { display: flex; min-width: 0; align-items: center; justify-content: space-between; gap: 16px; color: oklch(.21 .034 264.665); font-size: 12px; line-height: 16px; }
.usage-distribution-meta > strong { min-width: 0; overflow: hidden; color: oklch(.21 .034 264.665); font-weight: 600; text-overflow: ellipsis; white-space: nowrap; }
.usage-distribution-meta span { flex: 0 0 auto; color: oklch(.551 .027 264.364); font: 400 12px/16px var(--mono); }
.usage-distribution-meta span strong { color: oklch(.13 .028 261.692); font-weight: 700; }
.usage-track { display: block; width: 100%; height: 8px; overflow: hidden; border-radius: 9999px; background: oklch(.967 .003 264.542); }
.usage-fill { display: block; height: 100%; min-width: 2px; border-radius: inherit; background: oklch(.21 .034 264.665); transition: width 220ms ease; }
.usage-fill-dark { background: oklch(.21 .034 264.665); }
.usage-fill-indigo { background: oklch(.511 .262 276.966); }
.usage-fill-green { background: oklch(.596 .145 163.225); }
.usage-fill-amber { background: oklch(.666 .179 58.318); }
.usage-table-scroll { width: 100%; margin-top: 0; padding-top: 16px; overflow-x: auto; border-top: 1px solid oklch(.967 .003 264.542); overscroll-behavior-x: contain; }
.usage-table { width: 100%; border-collapse: collapse; text-align: left; font-size: 12px; line-height: 16px; }
.usage-table thead { border: 0; }
.usage-table thead tr { border-bottom: 1px solid oklch(.967 .003 264.542); color: oklch(.707 .022 261.325); font: 400 10px/13.3333px var(--mono); letter-spacing: .05em; text-transform: uppercase; }
.usage-table th { padding: 0 0 12px; font-weight: 600; }
.usage-table tbody { font-family: var(--mono); font-variant-numeric: tabular-nums; }
.usage-table tbody tr:not(:last-child) { border-bottom: 1px solid oklch(.967 .003 264.542); }
.usage-table td { padding: 12px 0; border: 0; color: oklch(.446 .03 256.802); white-space: normal; }
.usage-table td:first-child { color: oklch(.21 .034 264.665); font-family: var(--sans); font-weight: 600; }
.usage-table td:last-child { color: oklch(.13 .028 261.692); font-weight: 700; text-align: right; }
.usage-table tbody tr { transition: color 150ms,background 150ms; }
.usage-table tbody tr:hover { background: oklch(.985 .002 247.839 / .7); }
.usage-table .mono { font-variant-numeric: tabular-nums; }
@media (max-width: 900px) { .usage-metrics { grid-template-columns: repeat(2,minmax(0,1fr)); } }
@media (max-width: 639px) {
    .usage-header { align-items: flex-start; flex-direction: column; gap: 16px; }
    .usage-header h1 { font-size: 24px; }
    .usage-toolbar { align-items: stretch; flex-direction: column; gap: 12px; }
    .usage-periods { width: 100%; }
    .usage-period { flex: 1 1 0; }
    .usage-export { width: 100%; }
    .usage-metrics { grid-template-columns: 1fr; gap: 14px; }
    .usage-panel { padding: 20px; }
    .usage-table-scroll { width: calc(100% + 40px); margin: 0 -20px; padding: 0 20px; }
    .usage-table { min-width: 680px; }
}
.billing-stack { display: flex; min-width: 0; flex-direction: column; gap: 24px; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.billing-header-block { display: flex; min-width: 0; flex-direction: column; gap: 16px; margin-bottom: 4px; }
.billing-page-header { gap: 16px; margin-bottom: 0; }
.billing-top-up-button { display: inline-flex; width: auto; min-width: 46px; height: 34px; min-height: 34px; flex: 0 0 auto; align-items: center; justify-content: center; gap: 6px; padding: 0 12px; border: 1px solid #27272a; border-radius: 12px; background: #09090b; box-shadow: 0 1px 2px rgba(0,0,0,.12),inset 0 1px rgba(255,255,255,.12); color: #fff; cursor: pointer; transition: background 150ms,transform 100ms; }
.billing-top-up-button:hover { background: #27272a; }
.billing-top-up-button:active { transform: scale(.98); }
.billing-top-up-button svg { flex: 0 0 auto; }
.billing-conclusion { margin: 0; }
.billing-success { display: flex; min-width: 0; align-items: center; gap: 10px; padding: 12px 16px; border: 1px solid oklch(.905 .093 164.15 / .8); border-radius: 12px; color: oklch(.378 .077 168.94); background: oklch(.979 .021 166.113 / .7); font-size: 12px; font-weight: 500; line-height: 16px; }
.billing-success svg { flex: 0 0 auto; color: oklch(.596 .145 163.225); }
.billing-summary-grid { display: grid; grid-template-columns: repeat(3,minmax(0,1fr)); gap: 20px; }
.billing-card { display: flex; min-width: 0; min-height: 154px; flex-direction: column; gap: 12px; padding: 24px; overflow: hidden; border: 1px solid rgba(229,231,235,.8); border-radius: 16px; background: #fff; box-shadow: 0 1px 3px 0 rgba(0,0,0,.02),0 1px 2px -1px rgba(0,0,0,.02); }
.billing-card-header { display: flex; min-width: 0; align-items: center; justify-content: space-between; gap: 12px; }
.billing-card-header > svg { flex: 0 0 auto; color: #f59e0b; }
.billing-balance-card { border: 0; background: linear-gradient(135deg,#111827,#030712); color: #fff; }
.billing-balance-card .billing-card-header > svg { color: #34d399; }
.billing-eyebrow { min-width: 0; overflow: hidden; color: #9ca3af; font: 700 10px/15px var(--mono); letter-spacing: .05em; text-overflow: ellipsis; text-transform: uppercase; }
.billing-balance-card .billing-eyebrow { color: #9ca3af; }
.billing-balance-value { display: block; overflow-wrap: anywhere; color: #fff; font: 800 30px/1.2 var(--mono); letter-spacing: 0; }
.billing-card-footer { display: flex; min-width: 0; align-items: center; justify-content: space-between; gap: 12px; margin-top: auto; padding-top: 8px; border-top: 1px solid #1f2937; color: #9ca3af; font: 400 11px/16px var(--mono); }
.billing-card:not(.billing-balance-card) .billing-card-footer { border-top-color: #f3f4f6; color: #6b7280; }
.billing-card-footer > span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.billing-inline-top-up, .billing-toggle-button { display: inline-flex; flex: 0 0 auto; align-items: center; gap: 4px; padding: 0; border: 0; background: transparent; cursor: pointer; font: 700 11px/16px var(--mono); }
.billing-inline-top-up { color: #fff; }
.billing-inline-top-up:hover, .billing-toggle-button:hover { text-decoration: underline; }
.billing-toggle-button { color: #111827; }
.billing-auto-rule { display: block; max-width: 30ch; color: #111827; font-size: 14px; font-weight: 700; line-height: 20px; }
.billing-metering-description { margin: 0; color: #374151; font-size: 12px; font-weight: 500; line-height: 19px; }
.billing-markup-note { margin-top: auto; padding-top: 8px; border-top: 1px solid #f3f4f6; color: #047857; font: 600 11px/16px var(--mono); }
.billing-invoices-panel { padding: 24px; overflow: hidden; }
.billing-invoices-header { margin-bottom: 4px; }
.billing-invoices-header h2 { color: #030712; }
.billing-table-scroll { width: 100%; overflow-x: auto; overscroll-behavior-x: contain; }
.billing-table { width: 100%; min-width: 820px; border-collapse: collapse; text-align: left; font-size: 12px; line-height: 16px; }
.billing-table thead tr { border-bottom: 1px solid #f3f4f6; color: #9ca3af; font: 600 10px/13px var(--mono); letter-spacing: .04em; text-transform: uppercase; }
.billing-table th { padding: 0 0 12px; font-weight: 600; white-space: nowrap; }
.billing-table tbody tr { border-bottom: 1px solid #f3f4f6; transition: background 150ms; }
.billing-table tbody tr:last-child { border-bottom: 0; }
.billing-table tbody tr:hover { background: rgba(249,250,251,.8); }
.billing-table td { padding: 14px 0; vertical-align: middle; }
.billing-invoice-id, .billing-date, .billing-payment-method, .billing-amount { font-family: var(--mono); font-variant-numeric: tabular-nums; }
.billing-invoice-id { color: #111827; font-weight: 700; }
.billing-date, .billing-payment-method { color: #6b7280; }
.billing-description { color: #111827; }
.billing-amount { color: #030712; font-weight: 700; }
.billing-pdf-button { display: inline-flex; align-items: center; justify-content: flex-end; gap: 4px; padding: 0; border: 0; background: transparent; color: #111827; cursor: pointer; font-size: 12px; font-weight: 600; line-height: 16px; }
.billing-pdf-button:hover { color: #4b5563; text-decoration: underline; }
.billing-modal-layer { position: fixed; z-index: 80; inset: 0; display: flex; align-items: center; justify-content: center; padding: 16px; overflow-y: auto; }
.billing-modal-backdrop { position: fixed; z-index: 0; inset: 0; padding: 0; border: 0; outline: 0; background: rgba(3,7,18,.3); backdrop-filter: blur(12px); cursor: default; animation: billing-fade-in 150ms ease-out both; }
.billing-modal { position: relative; z-index: 1; width: min(512px,100%); margin: 32px auto; overflow: hidden; border: 1px solid #e5e7eb; border-radius: 16px; background: #fff; box-shadow: 0 25px 50px -12px rgba(0,0,0,.15); animation: billing-modal-in 180ms cubic-bezier(.2,.8,.2,1) both; }
.billing-modal-header { display: flex; min-width: 0; align-items: center; justify-content: space-between; gap: 20px; padding: 18px 24px; border-bottom: 1px solid #f3f4f6; }
.billing-modal-header > div { min-width: 0; }
.billing-modal-header h2 { margin: 0; color: #030712; font-size: 16px; font-weight: 700; line-height: 24px; }
.billing-modal-header p { margin: 2px 0 0; color: #6b7280; font-size: 12px; font-weight: 500; line-height: 16px; }
.billing-modal-close { width: 28px; height: 28px; flex: 0 0 auto; padding: 6px; border-radius: 8px; color: #9ca3af; }
.billing-modal-close:hover { color: #1f2937; background: #f3f4f6; }
.billing-modal-body { display: flex; flex-direction: column; gap: 16px; padding: 24px; }
.billing-field { display: flex; min-width: 0; flex-direction: column; gap: 7px; }
.billing-field label { color: #374151; font-size: 12px; font-weight: 600; line-height: 16px; }
.billing-field input { width: 100%; height: 38px; padding: 0 14px; border: 1px solid rgba(229,231,235,.9); border-radius: 12px; outline: 0; background: #fff; color: #111827; font-size: 12px; transition: border-color 150ms,box-shadow 150ms; }
.billing-field input::placeholder { color: #9ca3af; }
.billing-field input:focus { border-color: #111827; box-shadow: 0 0 0 2px rgba(17,24,39,.1); }
.billing-preset-grid { display: grid; grid-template-columns: repeat(3,minmax(0,1fr)); gap: 8px; }
.billing-preset { min-height: 38px; padding: 0 8px; border: 1px solid #e5e7eb; border-radius: 12px; background: #fff; color: #1f2937; cursor: pointer; font: 700 12px/16px var(--mono); transition: background 150ms,border-color 150ms,color 150ms,transform 100ms; }
.billing-preset:hover { background: #f9fafb; border-color: #d1d5db; }
.billing-preset:active { transform: scale(.98); }
.billing-preset.selected { border-color: #111827; background: #111827; color: #fff; }
.billing-payment-summary { display: flex; flex-direction: column; gap: 7px; padding: 12px; border: 1px solid rgba(229,231,235,.8); border-radius: 12px; background: #f9fafb; color: #6b7280; font-size: 12px; line-height: 16px; }
.billing-payment-summary > div { display: flex; align-items: center; justify-content: space-between; gap: 16px; }
.billing-payment-summary strong { color: #111827; font-weight: 600; }
.billing-payment-summary .billing-credit-amount { color: #047857; font-family: var(--mono); font-weight: 700; }
.billing-field-error { margin: -6px 0 0; color: #be123c; font-size: 11px; font-weight: 500; line-height: 16px; }
.billing-modal-actions { display: flex; align-items: center; justify-content: flex-end; gap: 8px; padding-top: 12px; border-top: 1px solid #f3f4f6; }
.billing-action-button { display: inline-flex; height: 34px; align-items: center; justify-content: center; padding: 0 12px; border: 1px solid rgba(229,231,235,.9); border-radius: 12px; cursor: pointer; font-size: 12px; font-weight: 500; line-height: 16px; transition: all 150ms; }
.billing-action-button.secondary { background: #fff; color: #111827; box-shadow: 0 1px 2px rgba(0,0,0,.03); }
.billing-action-button.secondary:hover { background: #f9fafb; border-color: #d1d5db; }
.billing-action-button.primary { border-color: #27272a; background: #09090b; color: #fff; box-shadow: 0 1px 2px rgba(0,0,0,.12),inset 0 1px rgba(255,255,255,.12); }
.billing-action-button.primary:hover { background: #27272a; }
.billing-action-button:disabled { opacity: .45; cursor: not-allowed; }
@keyframes billing-fade-in { from { opacity: 0; } }
@keyframes billing-modal-in { from { opacity: 0; transform: translateY(10px) scale(.95); } }
@media (max-width: 900px) { .billing-summary-grid { grid-template-columns: 1fr; } }
@media (max-width: 639px) {
    .billing-stack { gap: 18px; }
    .billing-page-header { align-items: flex-start; flex-direction: column; }
    .billing-card { min-height: 0; padding: 20px; }
    .billing-invoices-panel { padding: 20px; }
    .billing-table-scroll { width: calc(100% + 40px); margin: 0 -20px; padding: 0 20px; }
    .billing-modal-header, .billing-modal-body { padding-right: 18px; padding-left: 18px; }
}
@media (max-width: 420px) {
    .billing-preset-grid { grid-template-columns: repeat(2,minmax(0,1fr)); }
    .billing-modal-actions { align-items: stretch; flex-direction: column-reverse; }
    .billing-action-button { width: 100%; }
}
.logs-stack { display: flex; min-width: 0; flex-direction: column; gap: 24px; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.logs-page-header { display: flex; min-width: 0; align-items: flex-start; flex-direction: column; gap: 16px; margin-bottom: 0; }
.logs-header { display: flex; min-width: 0; align-items: center; justify-content: space-between; gap: 16px; }
.logs-header h1 { margin: 0; color: #030712; font-size: 28px; font-weight: 800; line-height: 1.333333; letter-spacing: -.025em; }
.logs-header p { margin: 4px 0 0; color: #6b7280; font-size: 14px; font-weight: 500; line-height: 20px; }
.logs-conclusion { display: flex; min-width: 0; align-items: center; gap: 12px; padding: 10px 16px; border: 1px solid oklch(90.5% .093 164.15 / .8); border-radius: 12px; color: oklch(37.8% .077 168.94); background: oklch(97.9% .021 166.113 / .7); box-shadow: 0 1px 2px rgba(0,0,0,.01); font-size: 12px; font-weight: 500; line-height: 16px; }
.logs-conclusion svg { flex: 0 0 auto; color: oklch(59.6% .145 163.225); }
.logs-conclusion span, .logs-conclusion p { margin: 0; line-height: 1.375; }
.logs-toolbar { display: flex; min-width: 0; align-items: center; justify-content: space-between; gap: 12px; }
.logs-search { position: relative; display: block; width: 288px; height: 38px; flex: 0 1 288px; min-width: 0; color: #9ca3af; }
.logs-search > svg { position: absolute; z-index: 1; top: 50%; left: 14px; pointer-events: none; transform: translateY(-50%); }
.logs-search input { width: 100%; height: 38px; min-width: 0; padding: 0 14px 0 38px; border: 1px solid rgba(229,231,235,.8); border-radius: 12px; outline: 0; background: rgba(249,250,251,.9); color: #111827; font-family: var(--sans); font-size: 12px; font-weight: 400; line-height: 16px; transition: background 150ms,border-color 150ms,box-shadow 150ms; }
.logs-search input:hover { background: rgba(243,244,246,.7); }
.logs-search input:focus { border-color: #111827; background: #fff; box-shadow: 0 0 0 2px rgba(17,24,39,.1); }
.logs-search input::placeholder { color: #9ca3af; }
.logs-refresh { width: 46px; min-width: 46px; height: 34px; flex: 0 0 auto; padding: 0; }
.logs-refresh svg { flex: 0 0 auto; color: #6b7280; }
.logs-refresh:hover svg { color: #111827; }
.logs-panel { padding: 24px; overflow: hidden; }
.logs-table-scroll { width: 100%; overflow-x: auto; overscroll-behavior-x: contain; }
.logs-table { width: 100%; border-collapse: collapse; text-align: left; font-size: 12px; line-height: 16px; }
.logs-table thead { border: 0; }
.logs-table thead tr { border-bottom: 1px solid #f3f4f6; color: #9ca3af; font: 400 10px/13.3333px var(--mono); letter-spacing: normal; text-transform: uppercase; }
.logs-table th { padding: 0 0 12px; font-weight: 600; white-space: nowrap; }
.logs-table th:first-child, .logs-table td:first-child { padding-left: 0; }
.logs-table th:last-child, .logs-table td:last-child { padding-right: 0; text-align: right; }
.logs-table tbody { font-family: var(--mono); font-variant-numeric: tabular-nums; }
.logs-table tbody tr { border-bottom: 1px solid #f3f4f6; cursor: pointer; transition: background 150ms; }
.logs-table tbody tr:last-child { border-bottom: 0; }
.logs-table tbody tr:hover { background: rgba(249,250,251,.82); }
.logs-table td { padding: 12px 0; border: 0; color: #6b7280; vertical-align: middle; white-space: nowrap; }
.logs-table .logs-mono { color: #6b7280; font-family: var(--mono); font-variant-numeric: tabular-nums; }
.logs-table .logs-model { color: #111827; font-family: var(--sans); font-weight: 600; }
.logs-model strong { display: block; overflow: hidden; color: #111827; font-size: 12px; font-weight: 600; text-overflow: ellipsis; white-space: nowrap; }
.logs-model small, .logs-tier { display: block; margin-top: 0; color: #9ca3af; font: 400 10px/13.3333px var(--mono); letter-spacing: 0; text-transform: none; }
.logs-table .logs-request-id { color: #111827; font-weight: 700; }
.logs-table .logs-status { padding-right: 0; }
.logs-status .badge-success, .logs-status.badge-success { font-size: 10px; line-height: 10px; }
.logs-table .logs-cost { color: #030712; font-weight: 700; }
.logs-arrow { display: inline-flex; align-items: center; justify-content: flex-end; gap: 4px; padding: 0; border: 0; background: transparent; color: #18181b; cursor: pointer; font: 600 12px/16px var(--sans); }
.logs-arrow:hover { color: #4b5563; text-decoration: underline; }
.logs-arrow svg { transition: transform 150ms; }
.logs-table tbody tr:hover .logs-arrow svg { transform: translateX(2px); }
.logs-drawer-layer { position: fixed; z-index: 50; inset: 0; overflow: hidden; }
.logs-drawer-backdrop { position: fixed; z-index: 0; inset: 0; border: 0; outline: 0; background: rgba(3,7,18,.25); backdrop-filter: blur(2px); cursor: default; animation: logs-fade-in 180ms ease-out both; }
.logs-drawer-shell { position: fixed; z-index: 1; top: 0; right: 0; bottom: 0; display: flex; width: 100%; max-width: 100%; pointer-events: none; }
.logs-drawer { position: relative; z-index: 1; display: flex; width: min(576px,100vw); min-width: 0; margin-left: auto; flex-direction: column; border-left: 1px solid rgba(229,231,235,.9); background: #fff; box-shadow: -20px 0 50px rgba(0,0,0,.1); pointer-events: auto; animation: logs-slide-in 220ms ease-out both; }
.logs-drawer-header { display: flex; min-width: 0; flex: 0 0 auto; align-items: center; justify-content: space-between; gap: 16px; padding: 18px 24px; border-bottom: 1px solid #f3f4f6; }
.logs-drawer-header > div { min-width: 0; }
.logs-drawer-header h2 { margin: 0; overflow-wrap: anywhere; color: #030712; font-size: 16px; font-weight: 700; line-height: 24px; }
.logs-drawer-header p { margin: 2px 0 0; overflow-wrap: anywhere; color: #6b7280; font-size: 12px; font-weight: 500; line-height: 16px; }
.logs-drawer-close { width: 28px; height: 28px; flex: 0 0 auto; padding: 6px; border-radius: 8px; color: #9ca3af; background: #fff; }
.logs-drawer-close:hover { color: #1f2937; background: #f3f4f6; }
.logs-drawer-body { display: flex; min-height: 0; flex: 1 1 auto; flex-direction: column; gap: 24px; padding: 24px; overflow-y: auto; overscroll-behavior: contain; color: #111827; font-size: 12px; line-height: 16px; }
.logs-drawer-summary { display: flex; flex-direction: column; gap: 8px; padding: 16px; border: 1px solid rgba(229,231,235,.7); border-radius: 12px; background: #f9fafb; }
.logs-drawer-summary > div:first-child, .logs-drawer-status { display: flex; min-width: 0; align-items: center; justify-content: space-between; gap: 12px; }
.logs-drawer-summary > div:first-child > span:first-child, .logs-drawer-status > span:first-child { color: #111827; font: 700 12px/16px var(--mono); }
.logs-drawer-metrics { display: grid; grid-template-columns: repeat(2,minmax(0,1fr)); gap: 12px; padding-top: 8px; font-family: var(--mono); }
.logs-drawer-metrics > div { display: flex; min-width: 0; flex-direction: column; gap: 2px; }
.logs-drawer-metrics span { display: block; overflow-wrap: anywhere; color: #6b7280; font: 500 10px/14px var(--mono); }
.logs-drawer-metrics strong { display: block; color: #111827; font: 700 14px/20px var(--mono); }
.logs-detail-section { display: block; min-width: 0; }
.logs-detail-section h3, .logs-detail-section h4 { margin: 0 0 8px; color: oklch(.21 .034 264.665); font: 700 11px/14.6667px var(--mono); letter-spacing: .05em; text-transform: uppercase; }
.logs-detail-card { display: block; min-width: 0; padding: 16px; border: 1px solid oklch(.967 .003 264.542); border-radius: 12px; background: oklch(.985 .002 247.839); color: oklch(.21 .034 264.665); font-family: var(--mono); }
.logs-detail-card > div { display: flex; min-width: 0; align-items: center; justify-content: space-between; gap: 0; }
.logs-detail-card > div + div { margin-top: 8px; }
.logs-detail-card > div:last-child { padding-top: 8px; border-top: 1px solid oklch(.928 .006 264.531 / .8); }
.logs-detail-card span { color: oklch(.446 .03 256.802); }
.logs-detail-card strong { color: oklch(.21 .034 264.665); font-weight: 700; text-align: right; }
.logs-detail-card > div:last-child span { color: oklch(.21 .034 264.665); font-weight: 700; }
.logs-detail-card > div:last-child strong { color: oklch(.508 .118 165.612); }
.logs-attestation { display: block; min-width: 0; padding: 16px; border: 1px solid oklch(.905 .093 164.15 / .8); border-radius: 12px; color: oklch(.262 .051 172.552); background: oklch(.979 .021 166.113 / .6); font-family: var(--mono); font-size: 11px; line-height: 14.6667px; }
.logs-attestation > div { display: flex; min-width: 0; align-items: center; gap: 8px; margin-bottom: 8px; }
.logs-attestation svg { flex: 0 0 auto; color: #059669; }
.logs-attestation strong { min-width: 0; overflow-wrap: anywhere; color: #064e3b; font-weight: 700; }
.logs-attestation p { margin: 0; color: oklch(.378 .077 168.94); font-family: var(--sans); font-size: 11px; line-height: 1.625; }
.logs-trace { margin: 0; padding: 12px; overflow-x: auto; border-radius: 12px; background: oklch(.13 .028 261.692); color: oklch(.928 .006 264.531); font: 400 10px/13.3333px var(--mono); white-space: pre; }
.logs-page-header + .logs-conclusion { margin-top: -8px; }
.logs-conclusion + .logs-toolbar { margin-top: 4px; }
@keyframes logs-fade-in { from { opacity: 0; } }
@keyframes logs-slide-in { from { transform: translateX(100%); } }
@media (max-width: 1100px) {
    .logs-table { min-width: 940px; }
}
@media (max-width: 639px) {
    .logs-stack { gap: 18px; }
    .logs-page-header { gap: 16px; }
    .logs-header { align-items: flex-start; flex-direction: column; gap: 16px; }
    .logs-header h1 { font-size: 24px; }
    .logs-toolbar { align-items: stretch; flex-direction: column; gap: 12px; }
    .logs-search { width: 100%; flex-basis: auto; }
    .logs-refresh { width: 100%; min-width: 0; }
    .logs-panel { padding: 20px; }
    .logs-table-scroll { width: calc(100% + 40px); margin: 0 -20px; padding: 0 20px; }
    .logs-table { min-width: 940px; }
    .logs-drawer-header, .logs-drawer-body { padding-right: 18px; padding-left: 18px; }
}
@media (max-width: 420px) {
    .logs-drawer-header { align-items: flex-start; }
    .logs-drawer-metrics { grid-template-columns: 1fr; }
    .logs-detail-card > div { align-items: flex-start; flex-direction: column; gap: 3px; }
    .logs-detail-card strong { text-align: left; }
}
@media (prefers-reduced-motion: reduce) { *, *::before, *::after { animation-duration: .01ms !important; transition-duration: .01ms !important; } }

/* Chat 首页使用独立命名空间，避免改变买方工作台现有布局。 */
.chat-app { display: flex; width: 100%; height: 100vh; min-height: 520px; overflow: hidden; background: #f8f9fa; color: #111827; font-family: var(--sans); }
.chat-sidebar { position: relative; z-index: 20; display: flex; width: 290px; min-width: 290px; height: 100%; flex-direction: column; padding-top: 16px; background: #fafafa; transition: width .2s ease, min-width .2s ease, transform .2s ease; }
.chat-sidebar.collapsed { width: 0; min-width: 0; overflow: hidden; border-right: 0; }
.chat-sidebar-header { display: flex; height: 56px; flex: 0 0 56px; align-items: center; justify-content: space-between; gap: 10px; padding: 0 12px; }
.chat-brand { display: inline-flex; min-width: 0; align-items: center; gap: 8px; padding: 4px; color: #111827; }
.chat-brand-logo { display: grid; width: 36px; height: 36px; place-items: center; }
.chat-brand strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 14px; font-weight: 800; line-height: 20px; letter-spacing: -.025em; }
.chat-conversation-new { display: flex; width: 100%; align-items: center; gap: 8px; margin: 0 0 12px; padding: 8px 10px; border: 1px solid #e5e7eb; border-radius: 9px; color: #374151; background: #fff; font-size: 12px; font-weight: 600; text-align: left; cursor: pointer; }
.chat-conversation-new:hover { border-color: #d1d5db; color: #111827; background: #fff; }
.chat-conversation-new:disabled { cursor: not-allowed; opacity: .45; }
.chat-conversation-list { display: flex; min-height: 0; flex: 1 1 auto; flex-direction: column; gap: 0; padding: 12px 8px; overflow-y: auto; }
.chat-conversation { display: flex; min-width: 0; align-items: stretch; border: 0; border-radius: 12px; }
.chat-conversation.active { border: 1px solid #e5e7eb; background: #fff; box-shadow: 0 1px 2px rgba(17,24,39,.03); }
.chat-conversation:not(:last-child) { margin-bottom: 4px; }
.chat-conversation-select { display: flex; min-width: 0; flex: 1 1 auto; align-items: center; gap: 8px; padding: 9px 10px; border: 0; border-radius: 10px; color: #6b7280; background: transparent; text-align: left; cursor: pointer; }
.chat-conversation-select svg { flex: 0 0 auto; color: #9ca3af; }
.chat-conversation.active .chat-conversation-select { color: #111827; font-weight: 700; }
.chat-conversation.active .chat-conversation-select svg { color: #111827; }
.chat-conversation-select:hover { color: #111827; background: rgba(255,255,255,.82); }
.chat-conversation-title { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 12px; }
.chat-conversation-delete { display: grid; width: 20px; height: 20px; flex: 0 0 auto; place-items: center; margin: 4px 10px 4px 0; padding: 0; border: 0; border-radius: 6px; color: #9ca3af; background: transparent; cursor: pointer; opacity: 0; }
.chat-conversation:hover .chat-conversation-delete { opacity: 1; }
.chat-conversation-delete:hover { color: #dc2626; background: #fef2f2; }
.chat-icon-button { display: inline-grid; width: 28px; height: 28px; flex: 0 0 auto; place-items: center; padding: 0; border: 0; border-radius: 8px; color: #6b7280; background: transparent; cursor: pointer; }
.chat-icon-button:hover { color: #111827; background: #f3f4f6; }
.chat-icon-button:focus-visible, .chat-collapsed-toggle:focus-visible, .chat-conversation-new:focus-visible, .chat-model-trigger:focus-visible, .chat-model-option:focus-visible, .chat-reasoning-stop:focus-visible, .chat-conversation-select:focus-visible, .chat-conversation-delete:focus-visible, .chat-message-copy:focus-visible, .chat-message-retry:focus-visible, .chat-thinking-toggle:focus-visible, .chat-send-button:focus-visible { outline: 2px solid #111827; outline-offset: 2px; }
.chat-main { position: relative; display: flex; min-width: 0; min-height: 0; flex: 1 1 auto; flex-direction: column; margin: 32px 0 0; overflow: hidden; border-top: 1px solid #e5e7eb; border-left: 1px solid #e5e7eb; border-radius: 16px 0 0 0; background: #fff; }
.chat-model-selector { position: relative; min-width: 0; }
.chat-model-trigger { display: flex; min-width: 300px; max-width: 420px; height: auto; align-items: center; gap: 8px; padding: 6px 12px; border: 1px solid #e5e7eb; border-radius: 12px; color: #111827; background: #fafafa; text-align: left; cursor: pointer; box-shadow: 0 1px 2px rgba(0,0,0,.02); }
.chat-model-trigger:hover { border-color: #d1d5db; background: #fff; }
.chat-model-trigger:disabled { cursor: not-allowed; opacity: .6; }
.chat-online-dot { width: 8px; height: 8px; flex: 0 0 auto; border-radius: 50%; background: #10b981; box-shadow: 0 0 0 3px rgba(16,185,129,.14); }
.chat-model-trigger strong { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font: 700 12px/16px var(--mono); }
.chat-model-trigger > svg { margin-left: auto; color: #9ca3af; transition: transform .15s ease; }
.chat-model-trigger[aria-expanded="true"] > svg { transform: rotate(180deg); }
.chat-model-backdrop { position: fixed; inset: 0; z-index: 39; width: 100%; height: 100%; padding: 0; border: 0; background: transparent; cursor: default; }
.chat-model-menu { position: absolute; bottom: calc(100% + 10px); left: 0; z-index: 40; display: flex; max-height: min(560px, calc(100vh - 76px)); flex-direction: column; overflow: hidden; padding: 8px; border: 1px solid #e5e7eb; border-radius: 14px; background: #fff; box-shadow: 0 24px 50px rgba(15,23,42,.16); }
.chat-model-options { display: flex; min-height: 0; max-height: 288px; flex-direction: column; gap: 2px; padding: 6px 0 0; overflow-y: auto; }
.chat-model-option { display: flex; min-width: 0; min-height: 38px; align-items: center; gap: 8px; padding: 9px 10px; border: 0; border-radius: 10px; color: #374151; background: #fff; text-align: left; cursor: pointer; }
.chat-model-option:hover { background: #f8fafc; }
.chat-model-option.selected { color: #1d4ed8; background: #eff6ff; }
.chat-model-option:disabled { cursor: not-allowed; opacity: .6; }
.chat-model-option-name { min-width: 0; overflow: hidden; flex: 1 1 auto; text-overflow: ellipsis; white-space: nowrap; font: 700 11px/16px var(--mono); }
.chat-model-option > svg { flex: 0 0 auto; color: #2563eb; }
.chat-reasoning-slider { position: relative; height: 28px; margin: 2px 9px 0; }
.chat-reasoning-track, .chat-reasoning-fill { position: absolute; top: 50%; left: 0; height: 5px; border-radius: 999px; transform: translateY(-50%); }
.chat-reasoning-track { width: 100%; background: #e5e7eb; }
.chat-reasoning-fill { background: #4b9cf5; transition: width .15s ease; }
.chat-reasoning-stop { position: absolute; top: 50%; display: grid; width: 18px; height: 18px; place-items: center; padding: 0; border: 0; border-radius: 50%; color: #cbd5e1; background: transparent; cursor: pointer; transform: translate(-50%, -50%); }
.chat-reasoning-stop::after { width: 5px; height: 5px; border-radius: 50%; background: currentColor; content: ""; }
.chat-reasoning-stop:hover { color: #4b9cf5; }
.chat-reasoning-stop.selected { color: #4b9cf5; background: #fff; box-shadow: 0 1px 5px rgba(59,130,246,.28); }
.chat-reasoning-stop.selected::after { width: 7px; height: 7px; background: currentColor; }
.chat-reasoning-stop:disabled { cursor: not-allowed; opacity: .6; }
.chat-content { display: flex; min-height: 0; flex: 1 1 auto; flex-direction: column; }
.chat-message-scroll { min-height: 0; flex: 1 1 auto; overflow-y: auto; overscroll-behavior: contain; padding: 24px; }
.chat-thread { width: min(768px, 100%); margin: 0 auto; padding: 0 0 16px; }
.chat-scroll-end { height: 0; scroll-margin-bottom: 12px; }
.chat-message { display: flex; min-width: 0; align-items: flex-start; gap: 14px; margin-bottom: 24px; }
.chat-message.user { justify-content: flex-end; }
.chat-message-body { display: flex; min-width: 0; max-width: 78%; flex-direction: column; align-items: flex-start; gap: 8px; }
.chat-message.user .chat-message-body { max-width: 85%; align-items: flex-end; }
.chat-message-avatar { display: grid; width: 32px; height: 32px; flex: 0 0 32px; place-items: center; margin-top: 1px; border-radius: 11px; }
.assistant-avatar { color: #fff; background: #09090b; box-shadow: 0 1px 2px rgba(0,0,0,.08); }
.user-avatar { color: #374151; border: 1px solid #e5e7eb; background: #f3f4f6; }
.chat-bubble { max-width: 100%; padding: 12px 16px; border-radius: 16px; font-size: 13px; line-height: 1.625; }
.user-bubble { color: #fff; background: #09090b; font-weight: 600; border-top-right-radius: 4px; }
.assistant-bubble { color: #111827; border: 1px solid #e5e7eb; background: #fff; box-shadow: 0 1px 2px rgba(0,0,0,.02); border-top-left-radius: 4px; }
.chat-message-content { min-width: 0; white-space: pre-wrap; overflow-wrap: anywhere; font-family: var(--sans); }
.chat-thinking { width: 100%; overflow: hidden; border: 1px solid rgba(229,231,235,.8); border-radius: 11px; background: rgba(249,250,251,.7); }
.chat-thinking-toggle { display: flex; width: 100%; align-items: center; justify-content: space-between; gap: 8px; padding: 6px 12px; border: 0; color: #6b7280; background: transparent; font: 500 11px/14.6667px var(--mono); cursor: pointer; }
.chat-thinking-toggle:hover { color: #111827; }
.chat-thinking-toggle > svg { flex: 0 0 auto; color: #9ca3af; transition: transform .15s ease; }
.chat-thinking-toggle[aria-expanded="true"] > svg { transform: rotate(180deg); }
.chat-thinking-label { display: inline-flex; min-width: 0; align-items: center; gap: 6px; }
.chat-thinking-label svg { color: #f59e0b; }
.chat-thinking-content { padding: 8px 10px 10px; border-top: 1px solid rgba(229,231,235,.6); color: #6b7280; background: rgba(255,255,255,.6); font: 11px/1.6 var(--mono); white-space: pre-wrap; }
.chat-streaming-bubble { display: inline-flex; align-items: center; gap: 8px; padding: 11px 14px; border: 1px solid #e5e7eb; border-radius: 16px; color: #6b7280; background: #fff; box-shadow: 0 1px 2px rgba(0,0,0,.02); font: 11px/16px var(--mono); }
.chat-streaming-dot { width: 8px; height: 8px; border-radius: 50%; background: #10b981; box-shadow: 0 0 0 0 rgba(16,185,129,.55); animation: chat-pulse 1.2s infinite; }
@keyframes chat-pulse { 70% { box-shadow: 0 0 0 6px rgba(16,185,129,0); } 100% { box-shadow: 0 0 0 0 rgba(16,185,129,0); } }
.chat-metrics-row { display: flex; min-width: 0; width: 100%; align-items: center; gap: 4px; padding: 4px 4px 0; }
.chat-inference-metrics { display: flex; min-width: 0; flex-wrap: wrap; align-items: center; gap: 8px; color: #6b7280; font: 10px/15px var(--mono); }
.chat-throughput-badge { display: inline-flex; align-items: center; gap: 4px; padding: 2px 8px; border: 1px solid rgba(167,243,208,.7); border-radius: 4px; color: #059669; background: #ecfdf5; font-weight: 700; white-space: nowrap; }
.chat-metric-separator { color: #9ca3af; }
.chat-metric-enclave { color: #4b5563; font-weight: 500; white-space: nowrap; }
.chat-metric-cost { color: #374151; font-weight: 700; white-space: nowrap; }
.chat-message-copy { display: inline-grid; width: 20px; height: 20px; flex: 0 0 auto; place-items: center; margin-left: auto; padding: 0; border: 0; border-radius: 6px; color: #9ca3af; background: transparent; cursor: pointer; }
.chat-message-copy:hover { color: #111827; background: #f3f4f6; }
.chat-message-retry { min-height: 24px; padding: 2px 8px; border: 1px solid #fecaca; border-radius: 6px; color: #b91c1c; background: #fff; font-size: 12px; cursor: pointer; }
.chat-message-retry:hover { background: #fef2f2; }
.chat-generation-status { margin: 0 0 8px; color: #4b5563; font-size: 12px; }
.chat-generation-notice { margin: 0 0 8px; color: #92400e; font-size: 12px; }
.chat-message-copy svg { transition: color .15s ease; }
.chat-message-copy:active svg { color: #059669; }
.chat-composer-area { position: relative; width: 100%; flex: 0 0 auto; margin: 0; padding: 24px; background: linear-gradient(to top, #fff 55%, rgba(255,255,255,.82), transparent); }
.chat-composer-inner { width: min(768px, 100%); margin: 0 auto; }
.chat-composer { position: relative; padding: 10px; border: 1px solid rgba(229,231,235,.9); border-radius: 16px; background: #fff; box-shadow: 0 1px 3px rgba(0,0,0,.04); transition: border-color .15s ease, box-shadow .15s ease; }
.chat-composer:focus-within { border-color: #111827; box-shadow: 0 0 0 2px rgba(17,24,39,.1); }
.chat-composer textarea { display: inline-block; width: 100%; min-height: 36px; max-height: 140px; resize: none; padding: 3px 6px 0; border: 0; outline: 0; color: #111827; background: transparent; font-size: 13px; font-weight: 500; line-height: 1.5; }
.chat-composer textarea::placeholder { color: #9ca3af; }
.chat-composer textarea:disabled { cursor: not-allowed; opacity: .65; }
.chat-composer-footer { display: flex; align-items: center; justify-content: flex-end; gap: 10px; margin-top: 4px; padding: 8px 4px 0; }
.chat-composer-footer .chat-model-selector { min-width: 0; }
.chat-composer-footer .chat-model-trigger { min-width: 0; max-width: min(250px, calc(100% - 42px)); padding: 6px 10px; gap: 6px; }
.chat-composer-footer .chat-model-trigger strong { max-width: 160px; font-size: 11px; }

.chat-send-button { display: inline-grid; width: 32px; height: 32px; flex: 0 0 32px; place-items: center; padding: 0; border: 0; border-radius: 50%; color: #fff; background: #09090b; cursor: pointer; box-shadow: 0 1px 2px rgba(0,0,0,.08); transition: background .15s ease, opacity .15s ease, transform .1s ease; }
.chat-send-button:hover { background: #27272a; }
.chat-send-button:active { transform: scale(.95); }
.chat-send-button:disabled { cursor: not-allowed; opacity: .4; }
.chat-stop-button { background: #dc2626; }
.chat-stop-button:hover { background: #b91c1c; }
.chat-empty-state { display: flex; min-height: 300px; align-items: center; justify-content: center; flex-direction: column; padding: 48px 20px; text-align: center; }
.chat-empty-logo { display: grid; width: 48px; height: 48px; place-items: center; margin-bottom: 16px; background: transparent; box-shadow: none; }
.chat-empty-state h1 { margin: 0 0 8px; color: #111827; font-size: 24px; font-weight: 800; letter-spacing: -.03em; }
.chat-empty-state p { max-width: 430px; margin: 0; color: #6b7280; font-size: 12px; line-height: 1.6; }
.chat-mobile-scrim { display: none; }
.chat-collapsed-toggle { position: absolute; top: 14px; left: 14px; z-index: 12; display: inline-grid; width: 28px; height: 28px; place-items: center; padding: 0; border: 1px solid #e5e7eb; border-radius: 8px; color: #6b7280; background: rgba(255,255,255,.96); cursor: pointer; box-shadow: 0 1px 2px rgba(17,24,39,.06); }
.chat-collapsed-toggle:hover { color: #111827; background: #fff; }
@media (max-width: 767px) {
    .chat-app { min-height: 100svh; }
    .chat-main { margin: 32px 0 0; border-radius: 14px 0 0 0; }
    .chat-sidebar { position: fixed; inset: 0 auto 0 0; width: min(290px, 86vw); min-width: 0; transform: translateX(0); box-shadow: 16px 0 35px rgba(15,23,42,.14); }
    .chat-sidebar.collapsed { width: min(290px, 86vw); min-width: 0; transform: translateX(-105%); }
    .chat-mobile-scrim { position: fixed; inset: 0; z-index: 15; display: block; width: 100%; height: 100%; padding: 0; border: 0; background: rgba(15,23,42,.28); cursor: pointer; }
    .chat-model-trigger { min-width: 0; max-width: min(245px, calc(100vw - 92px)); padding-right: 8px; padding-left: 8px; }
    .chat-model-trigger strong { font-size: 11px; }
    .chat-composer-footer .chat-model-menu { position: absolute; top: auto; right: auto; bottom: calc(100% + 10px); left: 0; max-height: min(560px, calc(100svh - 100px)); }
    .chat-thread { width: 100%; }
    .chat-message-scroll { padding: 16px; }
    .chat-composer-area { width: 100%; padding: 16px; }
    .chat-thread { padding-bottom: 16px; }
    .chat-message { gap: 9px; margin-bottom: 14px; }
    .chat-message-body { max-width: calc(100% - 41px); }
    .chat-message.user .chat-message-body { max-width: calc(100% - 41px); }
    .chat-bubble { padding: 12px 16px; font-size: 12px; line-height: 1.625; }
    .chat-composer-area { padding: 16px; }
    .chat-composer-footer { gap: 4px; }
}
@media (prefers-reduced-motion: reduce) {
    .chat-sidebar, .chat-thinking-toggle > svg, .chat-send-button { transition: none; }
    .chat-streaming-dot { animation: none; }
}
.model-chat-app { display: flex; width: 100%; height: 100vh; min-height: 620px; overflow: hidden; background: #fff; color: #111827; }
.model-chat-sidebar { display: flex; width: 280px; flex: 0 0 280px; flex-direction: column; border-right: 1px solid #e5e7eb; background: #fbfbfc; transition: width 180ms ease, flex-basis 180ms ease; }
.model-chat-sidebar.collapsed { width: 72px; flex-basis: 72px; }
.model-chat-brand { display: flex; min-height: 56px; align-items: center; gap: 9px; padding: 0 16px; border-bottom: 1px solid #f3f4f6; }
.model-chat-brand strong { flex: 1 1 auto; color: #111827; font-size: 14px; font-weight: 800; letter-spacing: -.025em; }
.model-chat-brand-mark, .model-chat-empty-mark { display: inline-flex; align-items: center; justify-content: center; }
.model-chat-icon-button { display: inline-flex; width: 32px; height: 32px; flex: 0 0 auto; align-items: center; justify-content: center; padding: 0; border: 0; border-radius: 10px; color: #6b7280; background: transparent; cursor: pointer; }
.model-chat-icon-button:hover { color: #111827; background: #f3f4f6; }
.model-chat-new-button { display: flex; align-items: center; justify-content: center; gap: 7px; height: 38px; margin: 16px; border: 1px solid #e5e7eb; border-radius: 11px; color: #111827; background: #fff; box-shadow: 0 1px 2px rgba(0,0,0,.03); cursor: pointer; font-size: 12px; font-weight: 700; }
.model-chat-new-button:hover { border-color: #d1d5db; background: #f9fafb; }
.model-chat-history-title { padding: 0 16px 8px; color: #9ca3af; font: 600 10px/15px var(--mono); letter-spacing: .04em; text-transform: uppercase; }
.model-chat-history { display: flex; min-height: 0; flex: 1 1 auto; flex-direction: column; gap: 3px; padding: 0 10px; overflow: auto; }
.model-chat-history-item { display: flex; min-width: 0; align-items: center; gap: 8px; padding: 10px 9px; border: 0; border-radius: 11px; color: #6b7280; background: transparent; cursor: pointer; font-size: 11px; font-weight: 600; line-height: 16px; text-align: left; }
.model-chat-history-item span:last-child { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.model-chat-history-item:hover, .model-chat-history-item.active { color: #111827; background: #fff; box-shadow: 0 1px 3px rgba(0,0,0,.04); }
.model-chat-history-dot { width: 6px; height: 6px; flex: 0 0 auto; border-radius: 999px; background: #d1d5db; }
.model-chat-history-item.active .model-chat-history-dot { background: #10b981; box-shadow: 0 0 0 3px rgba(16,185,129,.12); }
.model-chat-sidebar-footer { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 14px 16px; border-top: 1px solid #f3f4f6; color: #9ca3af; font: 500 10px/15px var(--mono); }
.model-chat-language { display: inline-flex; align-items: center; gap: 5px; color: #6b7280; }
.model-chat-sidebar.collapsed .model-chat-brand { justify-content: center; padding: 0 8px; }
.model-chat-sidebar.collapsed .model-chat-brand strong, .model-chat-sidebar.collapsed .model-chat-brand-action, .model-chat-sidebar.collapsed .model-chat-new-button span, .model-chat-sidebar.collapsed .model-chat-history-title, .model-chat-sidebar.collapsed .model-chat-history-item span:last-child, .model-chat-sidebar.collapsed .model-chat-sidebar-footer > span:first-child { display: none; }
.model-chat-sidebar.collapsed .model-chat-new-button { width: 38px; margin-right: auto; margin-left: auto; padding: 0; }
.model-chat-sidebar.collapsed .model-chat-history { padding: 0 8px; }
.model-chat-sidebar.collapsed .model-chat-history-item { justify-content: center; padding-right: 8px; padding-left: 8px; }
.model-chat-sidebar.collapsed .model-chat-sidebar-footer { justify-content: center; padding-right: 8px; padding-left: 8px; }
.model-chat-sidebar.collapsed .model-chat-language { font-size: 0; }
.model-chat-main { display: flex; min-width: 0; min-height: 0; flex: 1 1 auto; flex-direction: column; background: #fff; }
.model-chat-topbar { display: flex; min-height: 56px; align-items: center; gap: 12px; padding: 0 18px; border-bottom: 1px solid #f3f4f6; }
.model-chat-topbar-model { display: inline-flex; min-width: 0; align-items: center; gap: 8px; padding: 7px 12px; border: 1px solid #e5e7eb; border-radius: 11px; color: #111827; background: #fff; font: 700 12px/16px var(--mono); }
.model-chat-topbar-model > span:nth-child(2) { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.model-chat-context { color: #9ca3af; font-size: 10px; font-weight: 500; }
.model-chat-status-dot { width: 7px; height: 7px; flex: 0 0 auto; border-radius: 999px; background: #10b981; box-shadow: 0 0 0 3px rgba(16,185,129,.12); }
.model-chat-workspace-link { margin-left: auto; padding: 8px 13px; border-radius: 10px; color: #fff; background: #111827; box-shadow: 0 1px 2px rgba(0,0,0,.12); font-size: 11px; font-weight: 700; }
.model-chat-workspace-link:hover { background: #374151; }
.model-chat-content { position: relative; display: flex; min-height: 0; flex: 1 1 auto; flex-direction: column; align-items: center; padding: 24px 24px 0; overflow: auto; }
.model-chat-empty { display: flex; min-height: 0; flex: 1 1 auto; align-items: center; justify-content: center; flex-direction: column; padding: 32px 16px 56px; text-align: center; }
.model-chat-empty-mark { width: 64px; height: 64px; margin-bottom: 18px; border: 1px solid #f3f4f6; border-radius: 20px; background: #fffaf0; box-shadow: 0 8px 28px rgba(245,158,11,.08); }
.model-chat-empty h1 { margin: 0; color: #111827; font-size: 24px; font-weight: 800; letter-spacing: -.035em; }
.model-chat-empty p { margin: 8px 0 0; color: #9ca3af; font-size: 12px; font-weight: 500; }
.model-chat-thread { display: flex; width: min(820px,100%); min-height: 0; flex: 1 1 auto; flex-direction: column; gap: 14px; padding: 12px 0 24px; overflow: auto; }
.model-chat-message { max-width: min(720px,88%); padding: 12px 15px; border: 1px solid #f3f4f6; border-radius: 16px 16px 16px 4px; color: #374151; background: #fafafa; font-size: 13px; line-height: 1.65; }
.model-chat-message.user { align-self: flex-end; border-color: #111827; border-radius: 16px 16px 4px 16px; color: #fff; background: #111827; }
.model-chat-message p { margin: 0; white-space: pre-wrap; }
.model-chat-message-meta { margin-bottom: 4px; color: #9ca3af; font: 600 10px/15px var(--mono); }
.model-chat-message.user .model-chat-message-meta { color: #d1d5db; }
.model-chat-composer-wrap { position: relative; width: min(820px,100%); flex: 0 0 auto; padding-bottom: 12px; }
.model-chat-results { position: absolute; z-index: 5; right: 0; bottom: calc(100% - 2px); left: 0; max-height: min(380px,60vh); overflow: auto; border: 1px solid #e5e7eb; border-radius: 15px; background: rgba(255,255,255,.98); box-shadow: 0 18px 45px rgba(17,24,39,.12); backdrop-filter: blur(12px); }
.model-chat-result-item { display: block; width: 100%; padding: 12px 15px; border: 0; border-bottom: 1px solid #f3f4f6; color: #374151; background: transparent; cursor: pointer; text-align: left; }
.model-chat-result-item:last-child { border-bottom: 0; }
.model-chat-result-item:hover, .model-chat-result-item[aria-selected="true"] { background: #f9fafb; }
.model-chat-result-heading { display: flex; align-items: center; gap: 8px; }
.model-chat-result-heading strong { color: #111827; font-size: 12px; font-weight: 800; }
.model-chat-result-heading span { color: #9ca3af; font: 600 10px/15px var(--mono); }
.model-chat-result-item p { margin: 4px 0 5px; color: #6b7280; font-size: 11px; line-height: 16px; }
.model-chat-result-item small { color: #9ca3af; font: 500 10px/15px var(--mono); }
.model-chat-empty-result { padding: 18px 15px; color: #9ca3af; font-size: 12px; text-align: center; }
.model-chat-composer { padding: 8px 9px 9px; border: 1px solid #111827; border-radius: 17px; background: #fff; box-shadow: 0 7px 24px rgba(17,24,39,.08); }
.model-chat-model-input { display: flex; min-height: 35px; align-items: center; gap: 8px; padding: 0 8px; border-bottom: 1px solid #f3f4f6; color: #9ca3af; }
.model-chat-model-input input { min-width: 0; flex: 1 1 auto; height: 34px; padding: 0; border: 0; outline: 0; color: #111827; background: transparent; font-size: 12px; font-weight: 600; }
.model-chat-model-input input::placeholder { color: #9ca3af; font-weight: 500; }
.model-chat-selected-badge { max-width: 190px; overflow: hidden; padding: 4px 7px; border-radius: 7px; color: #6b7280; background: #f3f4f6; font: 500 10px/14px var(--mono); text-overflow: ellipsis; white-space: nowrap; }
.model-chat-composer textarea { display: block; width: 100%; min-height: 62px; padding: 12px 9px 7px; border: 0; outline: 0; color: #111827; background: transparent; font-size: 13px; line-height: 20px; resize: none; }
.model-chat-composer textarea::placeholder { color: #9ca3af; }
.model-chat-composer-footer { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 2px 2px 0 8px; }
.model-chat-hint { color: #9ca3af; font: 500 10px/15px var(--mono); }
.model-chat-send-button { display: inline-flex; width: 34px; height: 34px; flex: 0 0 auto; align-items: center; justify-content: center; padding: 0; border: 0; border-radius: 999px; color: #fff; background: #111827; cursor: pointer; }
.model-chat-send-button:hover { background: #374151; }
.model-chat-send-button:disabled { color: #9ca3af; background: #e5e7eb; cursor: not-allowed; }
.model-chat-footer { flex: 0 0 auto; padding: 2px 24px 14px; color: #9ca3af; font: 500 10px/15px var(--mono); text-align: center; }
@media (max-width: 760px) {
    .model-chat-sidebar { width: 72px; flex-basis: 72px; }
    .model-chat-sidebar:not(.collapsed) { width: 72px; flex-basis: 72px; }
    .model-chat-brand { justify-content: center; padding: 0 8px; }
    .model-chat-brand strong, .model-chat-brand-action, .model-chat-new-button span, .model-chat-history-title, .model-chat-history-item span:last-child, .model-chat-sidebar-footer > span:first-child { display: none; }
    .model-chat-new-button { width: 38px; margin: 16px auto; padding: 0; }
    .model-chat-history { padding: 0 8px; }
    .model-chat-history-item { justify-content: center; padding: 12px 8px; }
    .model-chat-sidebar-footer { justify-content: center; padding: 14px 8px; }
    .model-chat-language { font-size: 0; }
    .model-chat-content { padding-right: 14px; padding-left: 14px; }
    .model-chat-topbar { padding: 0 12px; }
    .model-chat-workspace-link { padding-right: 9px; padding-left: 9px; }
    .model-chat-footer { padding-right: 12px; padding-left: 12px; }
}
@media (max-width: 520px) {
    .model-chat-sidebar { display: none; }
    .model-chat-topbar-model { max-width: 62vw; }
    .model-chat-topbar-model .model-chat-context { display: none; }
    .model-chat-empty h1 { font-size: 21px; }
    .model-chat-result-item p { display: -webkit-box; overflow: hidden; -webkit-box-orient: vertical; -webkit-line-clamp: 2; }
}

/* Chat 搜索与流程卡片复用原布局，只扩展两处功能区。 */
/* 弹层锚定模型按钮，窄屏为发送按钮和页面边距留出空间。 */
.chat-composer-footer .chat-model-selector { position: relative; max-width: calc(100% - 52px); }
.chat-composer-footer .chat-model-trigger { max-width: min(250px, calc(100vw - 100px)); }
.chat-online-dot.pending { background: #9ca3af; box-shadow: none; }
.chat-composer-footer .chat-model-search { right: 0; bottom: calc(100% + 8px); left: auto; width: min(400px, calc(100vw - 84px)); max-height: min(400px, calc(100svh - 200px)); padding: 8px; }
.chat-reasoning-heading { display: flex; align-items: center; justify-content: space-between; gap: 8px; color: #374151; font-size: 12px; }
.chat-platform-badge { flex: 0 0 auto; padding: 3px 7px; border-radius: 5px; color: #92400e; background: #fffbeb; font-size: 10px; font-weight: 500; }
.chat-model-search-input { width: 100%; min-height: 32px; flex: 0 0 auto; margin-top: 6px; padding: 6px 10px; border: 1px solid #d1d5db; border-radius: 8px; background: #fff; font-size: 13px; line-height: 20px; }
.chat-model-search .chat-model-options { max-height: 220px; flex: 1 1 auto; overscroll-behavior: contain; }
.chat-model-search .chat-model-option { flex: 0 0 auto; min-height: 72px; }
.chat-model-option-copy { display: flex; flex: 1 1 auto; min-width: 0; flex-direction: column; gap: 4px; }
.chat-model-option-copy > span { color: #6b7280; font-size: 11px; line-height: 1.45; }
.chat-model-option-copy > small { color: #6b7280; font-size: 10px; }
.chat-model-hardware { display: flex; flex-wrap: wrap; gap: 2px 8px; }
.chat-model-hardware > span { white-space: nowrap; }
.chat-inline-button { flex: 0 0 auto; margin: 6px 0 0; padding: 9px; border: 0; border-radius: 8px; color: #2563eb; background: #f8fafc; font-size: 12px; cursor: pointer; }
/* 目录与版本共用弹层，长仓库名不能撑破移动端宽度。 */
.chat-catalog-heading { display: flex; align-items: center; gap: 8px; flex: 0 0 auto; font-size: 13px; line-height: 20px; }
.chat-catalog-heading strong { flex: 1; min-width: 0; overflow-wrap: anywhere; font-weight: 600; }
.chat-catalog-heading .chat-inline-button { margin: 0; }
.chat-model-search .chat-inline-button { padding: 6px 8px; font-weight: 500; line-height: 18px; }
.chat-catalog-feedback { flex: 0 0 auto; max-height: 90px; overflow-y: auto; overflow-wrap: anywhere; font-size: 11px; color: #92400e; }
.chat-model-search .chat-model-option { min-height: 32px; padding: 5px 8px; overflow-wrap: anywhere; }
.chat-model-search .chat-model-options { min-height: 44px; }
.chat-model-search .chat-model-option-name { white-space: normal; font: 600 13px/18px var(--sans); }
.chat-model-search .chat-model-option > .chat-model-option-name { font-size: 15px; line-height: 20px; }
.chat-model-search .chat-model-option-copy > small { overflow-wrap: anywhere; }
/* 资源详情只在需要时浮出，避免挤压模型列表和遮挡下载按钮。 */
.chat-model-search { overflow: visible; }
.chat-model-row { display: flex; min-width: 0; flex: 0 0 auto; flex-wrap: wrap; align-items: center; gap: 6px; border-radius: 10px; }
.chat-model-row.selected { background: #eff6ff; }
.chat-model-row > .chat-model-option { min-width: 0; flex: 1 1 0; background: transparent; }
.chat-model-resource { position: relative; z-index: 2; flex: 0 0 auto; }
.chat-model-resource-trigger { display: inline-grid; min-width: 32px; height: 28px; place-items: center; padding: 0 6px; border: 1px solid #bfdbfe; border-radius: 7px; color: #2563eb; background: #eff6ff; font-size: 10px; line-height: 1; cursor: help; }
.chat-model-resource-trigger:hover { border-color: #93c5fd; color: #1d4ed8; background: #dbeafe; }
.chat-model-resource-trigger:focus-visible { outline: 2px solid #2563eb; outline-offset: 2px; }
.chat-model-row-state { display: flex; min-width: 0; flex: 0 0 auto; max-width: 50%; align-items: center; justify-content: flex-end; gap: 6px; padding-right: 8px; }
.chat-model-preview { position: absolute; right: 8px; bottom: calc(100% + 8px); z-index: 4; width: min(340px, calc(100vw - 120px)); max-height: min(280px, calc(100svh - 220px)); min-width: 0; margin: 0; padding: 8px 10px; overflow-y: auto; border: 1px solid #dbeafe; border-radius: 8px; background: #f8fbff; box-shadow: 0 12px 28px rgba(15,23,42,.14); opacity: 0; visibility: hidden; pointer-events: none; transform: translateY(4px); transition: opacity .12s ease, visibility .12s ease, transform .12s ease; }
.chat-model-search:has(.chat-model-resource:hover, .chat-model-resource:focus-within, .chat-model-preview:hover) .chat-model-preview { opacity: 1; visibility: visible; pointer-events: auto; transform: translateY(0); }
.chat-model-preview-title { margin: 0; color: #1e3a8a; font-size: 11px; font-weight: 700; }
.chat-model-preview-source, .chat-model-preview-variant { margin: 4px 0 0; overflow-wrap: anywhere; color: #4b5563; font-size: 10px; line-height: 1.5; }
.chat-model-preview-variant { display: flex; flex-direction: column; gap: 2px; padding-top: 4px; border-top: 1px solid #e0ecff; }
.chat-model-preview-variant strong { color: #1f2937; font: 700 11px/16px var(--mono); }
.chat-model-link { margin-right: 6px; text-decoration: none; }
.chat-row-status { color: #6b7280; font-size: 11px; line-height: 16px; white-space: nowrap; }
.chat-row-status.available { color: #047857; }
.chat-row-status.preparing { color: #1d4ed8; }
.chat-row-status.failed { color: #b91c1c; }
.chat-row-icon-button { display: inline-grid; width: 30px; height: 30px; flex: 0 0 auto; place-items: center; padding: 0; border: 1px solid #e5e7eb; border-radius: 8px; color: #6b7280; background: #f9fafb; cursor: pointer; }
.chat-row-icon-button:hover { color: #4b5563; background: #f3f4f6; border-color: #d1d5db; }
.chat-row-icon-button:disabled, .chat-row-text-button:disabled { cursor: not-allowed; opacity: .5; }
.chat-row-text-button { flex: 0 0 auto; padding: 4px 8px; border: 0; border-radius: 6px; color: #2563eb; background: #fff; font-size: 11px; cursor: pointer; }
.chat-row-icon-button:focus-visible, .chat-row-text-button:focus-visible { outline: 2px solid #2563eb; outline-offset: 2px; }
.chat-search-empty { padding: 16px 8px; color: #6b7280; font-size: 12px; }
.chat-reasoning-heading { flex: 0 0 auto; margin-top: 8px; padding-top: 8px; border-top: 1px solid #e5e7eb; font-size: 12px; }
.chat-model-search .chat-reasoning-slider { min-height: 28px; flex: 0 0 auto; }
.chat-preparation { margin: 0 0 20px; padding: 16px; border: 1px solid #e5e7eb; border-radius: 12px; color: #374151; background: #fafafa; font-size: 12px; overflow-wrap: anywhere; }
.chat-preparation > header { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 8px; }
.chat-preparation > header strong { color: #111827; font: 600 13px/1.5 var(--mono); }
.chat-preparation-status { margin: 12px 0 4px; font-weight: 600; }
.chat-preparation-note { margin: 5px 0 10px; color: #6b7280; font-size: 11px; line-height: 1.6; }
.chat-hardware { margin: 14px 0; }
.chat-hardware > div { display: grid; grid-template-columns: 40px minmax(0, 1fr) auto; align-items: baseline; gap: 10px; padding: 6px 0; border-bottom: 1px solid #f0f0f0; font-size: 11px; }
.chat-hardware dt { font-weight: 600; }
.chat-hardware dd { margin: 0; color: #6b7280; }
.chat-check-complete { color: #047857; }
.chat-check-pending { color: #9ca3af; }
.chat-preparation-progress { display: flex; align-items: center; gap: 12px; margin: 14px 0; font-variant-numeric: tabular-nums; }
.chat-preparation-progress progress { width: 100%; height: 8px; accent-color: #111827; }
.chat-variant-list { display: flex; flex-direction: column; gap: 8px; margin: 12px 0; }
.chat-variant { display: flex; align-items: center; justify-content: space-between; gap: 12px; width: 100%; padding: 12px; border: 1px solid #d1d5db; border-radius: 9px; color: #374151; background: #fff; text-align: left; cursor: pointer; }
.chat-variant > span:first-child { display: flex; flex-direction: column; gap: 5px; }
.chat-variant > span:last-child { flex: 0 0 auto; color: #2563eb; font-size: 11px; }
.chat-variant small { color: #6b7280; font-size: 11px; line-height: 1.5; }
.chat-variant:hover { border-color: #6b7280; }
.chat-variant:disabled { cursor: not-allowed; opacity: .6; }
.chat-digest { margin: 12px 0; font-size: 11px; }
.chat-digest summary { cursor: pointer; }
.chat-digest code, .chat-local-path code { display: block; margin-top: 4px; color: #4b5563; font: 11px/1.6 var(--mono); word-break: break-all; }
.chat-local-path { margin: 12px 0; color: #047857; font-size: 11px; }
.chat-preparation-error { margin: 12px 0; padding: 10px; border-radius: 8px; color: #b91c1c; background: #fef2f2; white-space: pre-wrap; line-height: 1.7; }
.chat-preparation-actions { display: flex; gap: 8px; margin-top: 12px; }
.chat-preparation-actions:empty { display: none; }
.chat-flow-button { padding: 7px 12px; border: 1px solid #d1d5db; border-radius: 7px; color: #374151; background: #fff; font-size: 11px; cursor: pointer; }
.chat-flow-button.primary { border-color: #111827; color: #fff; background: #111827; }
.chat-flow-button:focus-visible, .chat-variant:focus-visible, .chat-inline-button:focus-visible, .chat-model-search-input:focus-visible { outline: 2px solid #2563eb; outline-offset: 2px; }
@media (max-width: 520px) {
    .chat-preparation { padding: 12px; }
    .chat-hardware > div { grid-template-columns: 34px minmax(0, 1fr); gap: 5px 8px; }
    .chat-hardware > div > span { grid-column: 2; }
    .chat-variant { flex-wrap: wrap; gap: 8px; }
}

@media (prefers-reduced-motion: reduce) { *, *::before, *::after { animation-duration: .01ms !important; transition-duration: .01ms !important; } }
.admin-settings-stack { display: flex; min-width: 0; flex-direction: column; gap: 24px; padding-bottom: 4px; animation: page-in 300ms ease-out both; }
.admin-settings-header { align-items: stretch; flex-direction: column; gap: 16px; margin-bottom: 0; }
.admin-settings-conclusion { margin: 0; }
.admin-settings-card { width: 100%; max-width: 672px; padding: 24px; }
.admin-settings-form { display: flex; min-width: 0; flex-direction: column; gap: 16px; font: 400 12px/16px var(--sans); }
.admin-settings-field { display: flex; min-width: 0; flex-direction: column; gap: 6px; }
.admin-settings-field label { color: #374151; font: 600 12px/16px var(--sans); }
.admin-settings-field input { width: 100%; height: 38px; min-width: 0; padding: 0 14px; border: 1px solid rgba(229,231,235,.9); border-radius: 12px; outline: 0; color: #111827; background: #fff; box-shadow: 0 1px 2px rgba(0,0,0,.02); font: 400 12px/16px var(--sans); transition: border-color 150ms,box-shadow 150ms; }
.admin-settings-field input:focus { border-color: #111827; box-shadow: 0 0 0 3px rgba(17,24,39,.08); }
.admin-settings-helper { display: block; color: #9ca3af; font: 400 10px/15px var(--mono); }
.admin-settings-actions { display: flex; justify-content: flex-end; padding-top: 12px; border-top: 1px solid #f3f4f6; }
.admin-settings-save { cursor: pointer; }
.admin-settings-saved-icon { display: inline-flex; color: #34d399; }
@media (max-width: 639px) {
    .admin-settings-header { gap: 16px; }
    .admin-settings-header h1 { font-size: 24px; }
    .admin-settings-card { padding: 20px; }
}
"#;
