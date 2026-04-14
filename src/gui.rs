#![windows_subsystem = "windows"]

mod coords;
mod qr;

use coords::parse_coordinates;
use qr::{generate_qr_rgba, save_qr_png};

use iced::widget::{button, canvas, column, container, image, row, text, text_input, Space};
use iced::widget::text as text_widget;
use iced::{Border, Color, Element, Font, Length, Padding, Subscription, Task, Theme};
use std::time::Instant;

const SEGOE_UI: Font = Font::with_name("Segoe UI");

fn load_window_icon() -> Option<iced::window::Icon> {
    let png_bytes = include_bytes!("../icon.png");
    let img = ::image::load_from_memory_with_format(png_bytes, ::image::ImageFormat::Png).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    iced::window::icon::from_rgba(rgba.into_raw(), w, h).ok()
}

fn main() -> iced::Result {
    iced::application("LocQR", App::update, App::view)
        .subscription(App::subscription)
        .font(include_bytes!("C:/Windows/Fonts/segoeui.ttf").as_slice())
        .default_font(SEGOE_UI)
        .theme(|_| custom_theme())
        .window(iced::window::Settings {
            size: iced::Size::new(480.0, 720.0),
            icon: load_window_icon(),
            ..Default::default()
        })
        .run()
}

fn custom_theme() -> Theme {
    Theme::custom(
        "LocQR Dark".to_string(),
        iced::theme::Palette {
            background: Color::from_rgb8(13, 13, 23),
            text: Color::from_rgb8(220, 220, 235),
            primary: Color::from_rgb8(0, 188, 212),
            success: Color::from_rgb8(0, 230, 160),
            danger: Color::from_rgb8(255, 82, 82),
        },
    )
}

#[derive(Debug, Clone)]
enum Message {
    InputChanged(String),
    Generate,
    Save,
    GeoResult(Option<GeoData>),
    OpenUrl,
    CopyUrl,
    CopyQr,
    ClearToast,
    Tick(Instant),
}

#[derive(Debug, Clone)]
struct GeoData {
    native_city: String,
    native_country: String,
    en_city: String,
    en_country: String,
}

struct App {
    input: String,
    status: Status,
    qr_handle: Option<image::Handle>,
    qr_rgba: Option<(u32, u32, Vec<u8>)>,
    maps_url: String,
    location: LocationState,
    toast: Option<String>,
    start: Instant,
    elapsed: f32,
}

impl Default for App {
    fn default() -> Self {
        Self {
            input: String::new(),
            status: Status::default(),
            qr_handle: None,
            qr_rgba: None,
            maps_url: String::new(),
            location: LocationState::default(),
            toast: None,
            start: Instant::now(),
            elapsed: 0.0,
        }
    }
}

struct HeaderDots {
    elapsed: f32,
}

impl<Message> canvas::Program<Message> for HeaderDots {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let t = self.elapsed;

        let dots: [(f32, f32, f32, f32, f32); 8] = [
            (0.15, 0.3, 3.0, 1.0, 0.7),
            (0.40, 0.6, 2.5, 1.3, 0.5),
            (0.65, 0.2, 3.5, 0.8, 0.8),
            (0.85, 0.5, 2.0, 1.6, 0.6),
            (0.25, 0.7, 2.8, 1.1, 0.4),
            (0.55, 0.4, 3.2, 0.9, 0.9),
            (0.75, 0.8, 2.2, 1.4, 0.55),
            (0.10, 0.5, 2.6, 1.7, 0.65),
        ];

        for (bx, by, radius, speed, phase) in &dots {
            let w = bounds.width;
            let h = bounds.height;
            let x = bx * w + (t * speed + phase).sin() * 30.0;
            let y = by * h + (t * speed * 0.7 + phase * 2.0).cos() * 20.0;
            let r = radius + (t * speed * 0.5 + phase).sin() * 1.5;
            let alpha = 0.15 + 0.15 * (t * speed * 0.3 + phase).sin();

            let circle = canvas::Path::circle(iced::Point::new(x, y), r);
            frame.fill(&circle, Color::from_rgba(0.0, 0.74, 0.83, alpha));
        }

        let grad_h = bounds.height;
        let steps = 20;
        for i in 0..steps {
            let frac = i as f32 / steps as f32;
            let y = frac * grad_h;
            let step_h = grad_h / steps as f32 + 1.0;
            let alpha = 0.06 * (1.0 - frac);
            frame.fill_rectangle(
                iced::Point::new(0.0, y),
                iced::Size::new(bounds.width, step_h),
                Color::from_rgba(0.0, 0.74, 0.83, alpha),
            );
        }

        vec![frame.into_geometry()]
    }
}

#[derive(Default)]
enum Status {
    #[default]
    Idle,
    Success(String),
    Error(String),
}

#[derive(Default)]
enum LocationState {
    #[default]
    None,
    Loading,
    Found {
        native: String,
        english: String,
    },
    Failed,
}

fn format_location(city: &str, country: &str) -> String {
    match (city.is_empty(), country.is_empty()) {
        (true, true) => String::new(),
        (true, false) => country.to_string(),
        (false, true) => city.to_string(),
        (false, false) => format!("{city}, {country}"),
    }
}

fn extract_location(body: &serde_json::Value) -> (String, String) {
    let addr = &body["address"];
    let city = addr["city"]
        .as_str()
        .or_else(|| addr["town"].as_str())
        .or_else(|| addr["village"].as_str())
        .or_else(|| addr["municipality"].as_str())
        .or_else(|| addr["county"].as_str())
        .or_else(|| addr["province"].as_str())
        .or_else(|| addr["state_district"].as_str())
        .or_else(|| addr["state"].as_str())
        .unwrap_or("")
        .to_string();
    let country = addr["country"].as_str().unwrap_or("").to_string();
    (city, country)
}

fn fetch_nominatim(lat: f64, lon: f64, lang: Option<&str>) -> Option<serde_json::Value> {
    let lang_param = lang.map(|l| format!("&accept-language={l}")).unwrap_or_default();
    let url = format!(
        "https://nominatim.openstreetmap.org/reverse?lat={lat}&lon={lon}&format=jsonv2&zoom=10{lang_param}"
    );
    let resp = ureq::get(&url)
        .set("User-Agent", "LocQR/0.1 (desktop app)")
        .call()
        .ok()?;
    let text = resp.into_string().ok()?;
    serde_json::from_str(&text).ok()
}

fn country_code_to_lang(cc: &str) -> Option<&'static str> {
    Some(match cc {
        "sa" | "ae" | "eg" | "iq" | "jo" | "kw" | "lb" | "ly" | "ma" | "om" | "qa"
        | "sy" | "tn" | "ye" | "bh" | "dz" | "sd" | "ps" | "mr" => "ar",
        "cn" | "tw" => "zh",
        "jp" => "ja",
        "kr" | "kp" => "ko",
        "ru" | "by" | "kg" | "kz" => "ru",
        "in" => "hi",
        "th" => "th",
        "il" => "he",
        "ir" | "af" => "fa",
        "tr" => "tr",
        "gr" | "cy" => "el",
        "ua" => "uk",
        "ge" => "ka",
        "am" => "hy",
        "bd" => "bn",
        "pk" => "ur",
        "lk" => "si",
        "mm" => "my",
        "kh" => "km",
        "la" => "lo",
        "vn" => "vi",
        "np" => "ne",
        "et" => "am",
        "br" | "pt" | "ao" | "mz" => "pt",
        "de" | "at" | "ch" | "li" => "de",
        "fr" | "sn" | "ci" | "ml" | "bf" | "ne" | "td" | "cg" | "cd" | "mg" => "fr",
        "es" | "mx" | "co" | "ar" | "pe" | "ve" | "cl" | "ec" | "gt" | "cu" | "bo"
        | "do" | "hn" | "py" | "sv" | "ni" | "cr" | "pa" | "uy" => "es",
        "it" => "it",
        "pl" => "pl",
        "ro" | "md" => "ro",
        "nl" | "be" | "sr" => "nl",
        "se" => "sv",
        "no" => "no",
        "dk" => "da",
        "fi" => "fi",
        "hu" => "hu",
        "cz" => "cs",
        "sk" => "sk",
        "bg" => "bg",
        "rs" | "ba" | "me" => "sr",
        "hr" => "hr",
        "si" => "sl",
        "ee" => "et",
        "lv" => "lv",
        "lt" => "lt",
        "id" => "id",
        "my" => "ms",
        _ => return None,
    })
}

fn reverse_geocode(lat: f64, lon: f64) -> Option<GeoData> {
    let en_body = fetch_nominatim(lat, lon, Some("en"))?;
    let (en_city, en_country) = extract_location(&en_body);
    let country_code = en_body["address"]["country_code"]
        .as_str()
        .unwrap_or("")
        .to_lowercase();

    let (native_city, native_country) = match country_code_to_lang(&country_code) {
        Some(lang) if lang != "en" => {
            std::thread::sleep(std::time::Duration::from_millis(1500));
            match fetch_nominatim(lat, lon, Some(lang)) {
                Some(native_body) => extract_location(&native_body),
                None => (en_city.clone(), en_country.clone()),
            }
        }
        _ => (en_city.clone(), en_country.clone()),
    };

    if native_city.is_empty() && native_country.is_empty() && en_city.is_empty() && en_country.is_empty() {
        return None;
    }

    Some(GeoData {
        native_city,
        native_country,
        en_city,
        en_country,
    })
}

impl App {
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::InputChanged(val) => {
                self.input = val;
                Task::none()
            }
            Message::Generate => {
                let trimmed = self.input.trim().to_string();
                if trimmed.is_empty() {
                    self.status = Status::Error("Please enter coordinates.".into());
                    self.qr_handle = None;
                    self.maps_url.clear();
                    self.location = LocationState::None;
                    return Task::none();
                }

                match parse_coordinates(&trimmed) {
                    Ok((lat, lon)) => {
                        let url = format!("https://www.google.com/maps?q={lat},{lon}");
                        self.maps_url = url.clone();

                        match generate_qr_rgba(&url, 256) {
                            Ok((w, h, rgba)) => {
                                self.qr_handle = Some(image::Handle::from_rgba(w, h, rgba.clone()));
                                self.qr_rgba = Some((w, h, rgba));
                                self.status = Status::Success(format!("{lat:.6}, {lon:.6}"));
                                self.location = LocationState::Loading;

                                Task::perform(
                                    async move { reverse_geocode(lat, lon) },
                                    Message::GeoResult,
                                )
                            }
                            Err(e) => {
                                self.status = Status::Error(e);
                                self.qr_handle = None;
                                self.qr_rgba = None;
                                self.location = LocationState::None;
                                Task::none()
                            }
                        }
                    }
                    Err(e) => {
                        self.status = Status::Error(e);
                        self.qr_handle = None;
                        self.qr_rgba = None;
                        self.maps_url.clear();
                        self.location = LocationState::None;
                        Task::none()
                    }
                }
            }
            Message::Save => {
                if !self.maps_url.is_empty() {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name("location_qr.png")
                        .add_filter("PNG Image", &["png"])
                        .save_file()
                    {
                        let _ = save_qr_png(&self.maps_url, &path.display().to_string(), 512);
                    }
                }
                Task::none()
            }
            Message::GeoResult(data) => {
                match data {
                    Some(geo) => {
                        let native = format_location(&geo.native_city, &geo.native_country);
                        let english = format_location(&geo.en_city, &geo.en_country);
                        self.location = LocationState::Found { native, english };
                    }
                    None => {
                        self.location = LocationState::Failed;
                    }
                }
                Task::none()
            }
            Message::OpenUrl => {
                if !self.maps_url.is_empty() {
                    let _ = open::that(&self.maps_url);
                }
                Task::none()
            }
            Message::CopyUrl => {
                if !self.maps_url.is_empty() {
                    self.toast = Some("URL copied to clipboard".into());
                    let write = iced::clipboard::write(self.maps_url.clone());
                    let clear = Task::perform(
                        async { std::thread::sleep(std::time::Duration::from_secs(2)); },
                        |_| Message::ClearToast,
                    );
                    return Task::batch([write, clear]);
                }
                Task::none()
            }
            Message::CopyQr => {
                if let Some((w, h, rgba)) = &self.qr_rgba {
                    if let Ok(mut clip) = arboard::Clipboard::new() {
                        let img = arboard::ImageData {
                            width: *w as usize,
                            height: *h as usize,
                            bytes: std::borrow::Cow::Borrowed(rgba),
                        };
                        let _ = clip.set_image(img);
                        self.toast = Some("QR image copied to clipboard".into());
                        return Task::perform(
                            async { std::thread::sleep(std::time::Duration::from_secs(2)); },
                            |_| Message::ClearToast,
                        );
                    }
                }
                Task::none()
            }
            Message::ClearToast => {
                self.toast = None;
                Task::none()
            }
            Message::Tick(now) => {
                self.elapsed = now.duration_since(self.start).as_secs_f32();
                Task::none()
            }
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        iced::time::every(std::time::Duration::from_millis(33)).map(Message::Tick)
    }

    fn view(&self) -> Element<'_, Message> {
        let accent = Color::from_rgb8(0, 188, 212);
        let gold = Color::from_rgb8(255, 196, 0);
        let dim = Color::from_rgb8(110, 110, 140);
        let faint = Color::from_rgb8(70, 70, 100);
        let surface = Color::from_rgb8(22, 22, 38);
        let border_color = Color::from_rgb8(45, 45, 72);

        // --- Header with animated background ---
        let dots_canvas = canvas(HeaderDots { elapsed: self.elapsed })
            .width(Length::Fill)
            .height(70);

        let title_col = column![
            text("LocQR").size(32).color(Color::WHITE).center().width(Length::Fill),
            text("coordinates  \u{2192}  QR code  \u{2192}  Google Maps")
                .size(13)
                .color(dim)
                .center()
                .width(Length::Fill),
        ]
        .align_x(iced::Alignment::Center)
        .width(Length::Fill)
        .spacing(4);

        let header = iced::widget::stack![
            dots_canvas,
            container(title_col)
                .width(Length::Fill)
                .height(70)
                .center_x(Length::Fill)
                .center_y(70),
        ];

        // --- Input section ---
        let input_label = text("COORDINATES").size(11).color(accent);

        let input_field = text_input("40.7128, -74.0060  or  40°42'46\"N 74°0'21\"W", &self.input)
            .on_input(Message::InputChanged)
            .on_submit(Message::Generate)
            .padding(10)
            .size(14);

        let generate_btn = button(
            text("Generate QR").size(14).color(Color::from_rgb8(13, 13, 23)),
        )
        .padding(Padding::from([8, 20]))
        .on_press(Message::Generate)
        .style(|theme, status| {
            let base = button::primary(theme, status);
            button::Style {
                border: Border {
                    radius: 8.0.into(),
                    ..base.border
                },
                ..base
            }
        });

        let mut buttons = row![generate_btn].spacing(10);

        if self.qr_handle.is_some() {
            let save_btn = button(text("Save PNG").size(13))
                .padding(Padding::from([8, 16]))
                .on_press(Message::Save)
                .style(|theme, status| {
                    let base = button::secondary(theme, status);
                    button::Style {
                        border: Border {
                            radius: 8.0.into(),
                            ..base.border
                        },
                        ..base
                    }
                });
            buttons = buttons.push(save_btn);
        }

        let input_card = card(
            surface,
            border_color,
            column![
                input_label,
                input_field,
                Space::with_height(4),
                container(buttons).width(Length::Fill).center_x(Length::Fill),
            ]
            .spacing(8)
            .align_x(iced::Alignment::Center),
        );

        // --- Status ---
        let status_row: Element<Message> = match &self.status {
            Status::Idle => Space::with_height(0).into(),
            Status::Success(coords) => text(format!("\u{2714}  {coords}"))
                .size(13)
                .color(Color::from_rgb8(0, 230, 160))
                .center()
                .width(Length::Fill)
                .into(),
            Status::Error(msg) => text(format!("\u{2716}  {msg}"))
                .size(13)
                .color(Color::from_rgb8(255, 82, 82))
                .center()
                .width(Length::Fill)
                .into(),
        };

        // --- QR + Location display ---
        let qr_section: Element<Message> = if let Some(handle) = &self.qr_handle {
            let qr_img = container(
                image(handle.clone())
                    .width(240)
                    .height(240),
            )
            .padding(8)
            .style(|_theme| container::Style {
                background: Some(iced::Background::Color(Color::WHITE)),
                border: Border {
                    radius: 8.0.into(),
                    width: 2.0,
                    color: Color::from_rgb8(0, 188, 212),
                },
                ..Default::default()
            });

            let copy_icon_style = |_theme: &Theme, _status: button::Status| button::Style {
                background: Some(iced::Background::Color(Color::from_rgb8(35, 35, 55))),
                text_color: Color::from_rgb8(180, 180, 200),
                border: Border {
                    radius: 6.0.into(),
                    width: 1.0,
                    color: Color::from_rgb8(60, 60, 90),
                },
                ..Default::default()
            };

            let copy_qr_icon = button(
                text("\u{1F4CB}").size(14).shaping(text_widget::Shaping::Advanced),
            )
            .padding(Padding::from([4, 6]))
            .on_press(Message::CopyQr)
            .style(copy_icon_style);

            let qr_with_copy = container(
                row![qr_img, copy_qr_icon]
                    .spacing(6)
                    .align_y(iced::Alignment::Start),
            )
            .width(Length::Fill)
            .center_x(Length::Fill);

            let location_display: Element<Message> = match &self.location {
                LocationState::None => Space::with_height(0).into(),
                LocationState::Loading => text("Locating...").size(13).color(dim).into(),
                LocationState::Found { native, english } => {
                    let same = native == english;
                    let mut loc_col = column![].spacing(2).align_x(iced::Alignment::Center);

                    if !native.is_empty() {
                        loc_col = loc_col.push(
                            text(format!("\u{200E}{native}"))
                                .size(16)
                                .color(gold)
                                .font(SEGOE_UI)
                                .shaping(text_widget::Shaping::Advanced)
                                .width(Length::Fill)
                                .center(),
                        );
                    }
                    if !same && !english.is_empty() {
                        loc_col = loc_col.push(
                            text(english)
                                .size(14)
                                .color(Color::from_rgb8(200, 200, 220))
                                .font(SEGOE_UI)
                                .shaping(text_widget::Shaping::Advanced)
                                .width(Length::Fill)
                                .center(),
                        );
                    }

                    loc_col.into()
                }
                LocationState::Failed => {
                    text("Location not found").size(12).color(faint).into()
                }
            };

            let url_btn = button(
                text(&self.maps_url).size(11).color(accent),
            )
            .padding(0)
            .on_press(Message::OpenUrl)
            .style(|_theme, _status| button::Style {
                background: None,
                ..Default::default()
            });

            let copy_btn = button(
                text("\u{1F4CB}").size(14).shaping(text_widget::Shaping::Advanced),
            )
            .padding(Padding::from([4, 6]))
            .on_press(Message::CopyUrl)
            .style(copy_icon_style);

            let url_row = container(
                row![url_btn, copy_btn]
                    .spacing(6)
                    .align_y(iced::Alignment::Center),
            )
            .width(Length::Shrink);

            card(
                surface,
                border_color,
                column![qr_with_copy, location_display, url_row]
                    .spacing(10)
                    .align_x(iced::Alignment::Center),
            )
            .into()
        } else {
            container(
                column![
                    text("\u{1F4CD}").size(28).color(faint),
                    text("Your QR code will appear here").size(14).color(faint),
                ]
                .spacing(8)
                .align_x(iced::Alignment::Center),
            )
            .padding(40)
            .width(Length::Fill)
            .center_x(Length::Fill)
            .into()
        };

        // --- Footer ---
        let footer = row![
            text("decimal").size(11).color(faint),
            text(" \u{00b7} ").size(11).color(border_color),
            text("DMS").size(11).color(faint),
            text(" \u{00b7} ").size(11).color(border_color),
            text("cardinal N/S/E/W").size(11).color(faint),
            text(" \u{00b7} ").size(11).color(border_color),
            text("any format").size(11).color(gold),
        ]
        .align_y(iced::Alignment::Center);

        // --- Toast ---
        let toast_row: Element<Message> = if let Some(msg) = &self.toast {
            container(
                text(format!("\u{2714}  {msg}"))
                    .size(13)
                    .color(Color::from_rgb8(13, 13, 23)),
            )
            .padding(Padding::from([6, 14]))
            .style(|_theme| container::Style {
                background: Some(iced::Background::Color(Color::from_rgb8(0, 230, 160))),
                border: Border {
                    radius: 8.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
        } else {
            Space::with_height(0).into()
        };

        // --- Main layout ---
        let content = column![
            header,
            Space::with_height(16),
            input_card,
            Space::with_height(6),
            status_row,
            Space::with_height(6),
            qr_section,
            Space::with_height(6),
            container(toast_row).width(Length::Fill).center_x(Length::Fill),
            Space::with_height(Length::Fill),
            container(footer).width(Length::Fill).center_x(Length::Fill),
        ]
        .spacing(0)
        .padding(24)
        .width(Length::Fill);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

fn card<'a>(
    bg: Color,
    border_color: Color,
    content: impl Into<Element<'a, Message>>,
) -> container::Container<'a, Message> {
    container(content)
        .padding(16)
        .width(Length::Fill)
        .style(move |_theme| container::Style {
            background: Some(iced::Background::Color(bg)),
            border: Border {
                radius: 12.0.into(),
                width: 1.0,
                color: border_color,
            },
            ..Default::default()
        })
}
