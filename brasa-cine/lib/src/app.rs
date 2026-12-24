// Migrated to the new public API (M01 prelude + M02 `ui!`):
// most screens below are `ui!` declarations expanding to the
// same builders as before; dynamic collections (`filters`,
// `grid_row`) and the MaterialApp/Scaffold shell stay as
// builder code because they compose already-built `View`s.
use kairux::Transition;
use kairux::prelude::*;
use kairux::runtime::TickOutcome;
use kairux::widgets::{AppBar, RgbImage};
use std::time::Duration;

const INK: Color = Color(250, 243, 239);
const MUTED: Color = Color(187, 173, 180);
const ACCENT: Color = Color(255, 133, 92);
const DARK: Color = Color(15, 14, 19);
const CARD: Color = Color(29, 26, 34);
const PILL: Color = Color(42, 37, 48);
const LINE: Color = Color(55, 47, 59);
const OPEN: u64 = 100;
const SAVE: u64 = 200;

struct Film {
    title: &'static str,
    genre: &'static str,
    rating: &'static str,
    duration: &'static str,
    synopsis: &'static str,
    image: &'static [u8],
}

const FILMS: [Film; 4] = [
    Film {
        title: "Horizonte rojo",
        genre: "Ciencia ficción",
        rating: "8,6",
        duration: "112 min",
        synopsis: "Una cartógrafa cruza un desierto de cobre para descubrir por qué un observatorio abandonado sigue enviando señales.",
        image: include_bytes!("../../assets/images/film-0.rgb"),
    },
    Film {
        title: "Ciudad de lluvia",
        genre: "Suspenso",
        rating: "8,1",
        duration: "98 min",
        synopsis: "Una fotógrafa de madrugada sigue una pista entre calles inundadas y luces de neón.",
        image: include_bytes!("../../assets/images/film-1.rgb"),
    },
    Film {
        title: "Cumbre blanca",
        genre: "Aventura",
        rating: "7,9",
        duration: "105 min",
        synopsis: "Dos guías deben alcanzar un refugio antes de que una tormenta borre el camino.",
        image: include_bytes!("../../assets/images/film-2.rgb"),
    },
    Film {
        title: "Marea de luna",
        genre: "Aventura",
        rating: "8,3",
        duration: "116 min",
        synopsis: "Una navegante encuentra en el mar una carta que cambia el rumbo de su travesía.",
        image: include_bytes!("../../assets/images/film-3.rgb"),
    },
];

#[derive(Default)]
pub(crate) struct App {
    saved: [bool; FILMS.len()],
    library: bool,
    featured: usize,
    filter: Option<&'static str>,
    detail: Option<usize>,
    screen_motion: Entrance,
    film_motion: Entrance,
    grid_motion: Entrance,
    save_motion: [Option<Transition>; FILMS.len()],
}

#[derive(Default)]
struct Entrance(Option<Transition>);

impl Entrance {
    fn play(&mut self) {
        let mut motion = Transition::new(0);
        motion.retarget(u16::MAX, 270);
        self.0 = Some(motion);
    }

    fn opacity(&self) -> u8 {
        self.0.map_or(255, |motion| (motion.value() >> 8) as u8)
    }

    fn advance(&mut self, elapsed_ms: u32) -> bool {
        self.0
            .as_mut()
            .is_some_and(|motion| motion.advance(elapsed_ms))
    }
}

impl App {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    fn catalog(&self, theme: &MaterialTheme) -> View {
        // `featured` is invariantly a valid index (on_click modulos).
        let movie = &FILMS[self.featured];
        let hero_opacity = self.film_motion.opacity().min(self.screen_motion.opacity());
        let items: Vec<(usize, &Film)> = FILMS
            .iter()
            .enumerate()
            .filter(|&(index, film)| {
                if self.library {
                    self.saved[index]
                } else {
                    self.filter.is_none_or(|genre| genre == film.genre)
                }
            })
            .collect();
        ui! {
            Column {
                stretch: true,
                padding: 15.0,
                spacing: 15.0,
                if !self.library {
                    Column {
                        stretch: true,
                        spacing: 8.0,
                        background: CARD,
                        rounded: 20.0,
                        outline: LINE,
                        art(movie, 400, 190, hero_opacity) {}
                        Column {
                            stretch: true,
                            padding: 14.0,
                            spacing: 6.0,
                            label(theme, movie.genre, 12.0, ACCENT, FontWeight::Bold) {}
                            label(theme, movie.title, 31.0, INK, FontWeight::Bold) {}
                            label(theme, format!("{}  ·  {}", movie.rating, movie.duration), 13.0, MUTED, FontWeight::Regular) {}
                            Row {
                                spacing: 7.0,
                                Button("Ver ficha") {
                                    id: ButtonId(6),
                                    text_color: DARK,
                                    background: ACCENT,
                                    rounded: 12.0,
                                    padding: 9.0,
                                    flex: 1
                                }
                                Button("‹") {
                                    id: ButtonId(3),
                                    text_color: INK,
                                    background: PILL,
                                    rounded: 12.0,
                                    padding: 9.0
                                }
                                label(theme, format!("{:02} / {:02}", self.featured + 1, FILMS.len()), 12.0, MUTED, FontWeight::Medium) {
                                    padding: 9
                                }
                                Button("›") {
                                    id: ButtonId(4),
                                    text_color: INK,
                                    background: PILL,
                                    rounded: 12.0,
                                    padding: 9.0
                                }
                            }
                        }
                    }
                    label(theme, "Cartelera", 23.0, INK, FontWeight::Bold) {}
                    filters(self.filter) {}
                } else {
                    label(theme, "Películas guardadas", 23.0, INK, FontWeight::Bold) {}
                }
                if items.is_empty() {
                    label(theme, "Guarda películas para encontrarlas aquí.", 15.0, MUTED, FontWeight::Regular) {}
                }
                for pair in items.chunks(2) {
                    grid_row(self, theme, pair) {}
                }
            }
        }
    }

    fn card(&self, theme: &MaterialTheme, index: usize, film: &Film) -> View {
        let cover_opacity = self.grid_motion.opacity().min(self.screen_motion.opacity());
        ui! {
            Column {
                stretch: true,
                spacing: 7.0,
                padding: 8.0,
                rounded: 13.0,
                background: CARD,
                outline: LINE,
                Button("") {
                    id: ButtonId(OPEN + index as u64),
                    background: CARD,
                    rounded: 13.0,
                    art(film, 146, 119, cover_opacity) {}
                }
                label(theme, film.title, 15.0, INK, FontWeight::Bold) {}
                label(theme, film.duration, 12.0, MUTED, FontWeight::Regular) {}
                save_button(self, index) {}
            }
        }
    }

    fn details(&self, theme: &MaterialTheme, index: usize) -> View {
        let film = &FILMS[index];
        let opacity = self.screen_motion.opacity();
        ui! {
            Column {
                stretch: true,
                padding: 14.0,
                spacing: 13.0,
                Button("Volver al catálogo") {
                    id: ButtonId(5),
                    text_color: INK,
                    background: PILL,
                    rounded: 12.0,
                    padding: 9.0
                }
                art(film, 400, 210, opacity) {}
                label(theme, film.genre, 13.0, ACCENT, FontWeight::Bold) {}
                label(theme, film.title, 33.0, INK, FontWeight::Bold) {}
                label(theme, format!("{}  ·  {}", film.rating, film.duration), 16.0, MUTED, FontWeight::Medium) {}
                Text(film.synopsis) {
                    font_size: 16.0,
                    color: INK,
                    wrap: TextWrap::Word
                }
                save_button(self, index) {}
            }
        }
    }
}

impl Application for App {
    fn config(&self) -> std::io::Result<AppConfig> {
        concat!("title = Brasa Cine\ntheme = dark\nfont = roboto\n", "").parse()
    }

    fn build(&self, theme: &MaterialTheme) -> View {
        let mut cinema_theme = theme.clone();
        cinema_theme.colors.elevated = CARD;
        MaterialApp::new(&cinema_theme).build(|theme| {
            let page = self
                .detail
                .map_or_else(|| self.catalog(theme), |index| self.details(theme, index));
            let offset = usize::from(255 - self.screen_motion.opacity()) * 10 / 255;
            let page = Column::new()
                .stretch()
                .child(SizedBox::new().height(offset))
                .child(page);
            let scroll = VerticalScroll::new(ScrollId(match (self.detail, self.library) {
                (Some(_), _) => 2,
                (None, true) => 3,
                (None, false) => 1,
            }))
            .content_max_width(430)
            .child(page)
            .flex(1);
            let saved_count = self.saved.iter().filter(|&&saved| saved).count();
            let nav_label = if saved_count == 0 {
                "Mi lista".to_owned()
            } else {
                format!("Mi lista · {saved_count}")
            };
            let explore_selected = !self.library && self.detail.is_none();
            let library_selected = self.library && self.detail.is_none();
            let footer = ui! {
                Row {
                    padding: 11.0,
                    spacing: 9.0,
                    background: CARD,
                    Button("Explorar") {
                        id: ButtonId(1),
                        text_color: if explore_selected { DARK } else { INK },
                        background: if explore_selected { ACCENT } else { PILL },
                        rounded: 12.0,
                        padding: 9.0,
                        flex: 1
                    }
                    Button(nav_label) {
                        id: ButtonId(2),
                        text_color: if library_selected { DARK } else { INK },
                        background: if library_selected { ACCENT } else { PILL },
                        rounded: 12.0,
                        padding: 9.0,
                        flex: 1
                    }
                }
            };
            let body = Column::new().stretch().child(scroll).child(footer).build();
            let top = AppBar::new().height(29).title(label(
                theme,
                "Brasa Cine",
                23.0,
                INK,
                FontWeight::Bold,
            ));
            Scaffold::new(body).background(DARK).appbar(top)
        })
    }

    fn on_click(&mut self, id: ButtonId) {
        let before = (self.library, self.detail, self.featured, self.filter);
        match id.0 {
            1 | 2 => {
                self.library = id.0 == 2;
                self.detail = None;
            }
            3 => self.featured = (self.featured + FILMS.len() - 1) % FILMS.len(),
            4 => self.featured = (self.featured + 1) % FILMS.len(),
            5 => self.detail = None,
            6 => self.detail = Some(self.featured),
            10 => self.filter = None,
            11 => self.filter = Some("Ciencia ficción"),
            12 => self.filter = Some("Suspenso"),
            13 => self.filter = Some("Aventura"),
            id if (OPEN..OPEN + FILMS.len() as u64).contains(&id) => {
                self.detail = Some((id - OPEN) as usize)
            }
            id if (SAVE..SAVE + FILMS.len() as u64).contains(&id) => {
                let index = (id - SAVE) as usize;
                self.saved[index] = !self.saved[index];
                let motion = self.save_motion[index].get_or_insert_with(|| {
                    Transition::new(if self.saved[index] { 0 } else { u16::MAX })
                });
                motion.retarget(if self.saved[index] { u16::MAX } else { 0 }, 200);
            }
            _ => {}
        }
        if (self.library, self.detail) != (before.0, before.1) {
            self.screen_motion.play();
        }
        if self.featured != before.2 {
            self.film_motion.play();
        }
        if self.filter != before.3 {
            self.grid_motion.play();
        }
    }

    fn tick(&mut self, elapsed: Duration) -> TickOutcome {
        let milliseconds = elapsed.as_millis().min(u128::from(u32::MAX)) as u32;
        let mut active = self.screen_motion.advance(milliseconds)
            | self.film_motion.advance(milliseconds)
            | self.grid_motion.advance(milliseconds);
        for motion in self.save_motion.iter_mut().flatten() {
            active |= motion.advance(milliseconds);
        }
        TickOutcome::new(active, active)
    }
}

/// Save toggle for one film (custom-function node in `ui!`).
fn save_button(app: &App, index: usize) -> View {
    let selected = app.saved[index];
    let progress = app.save_motion[index].map_or(if selected { 255 } else { 0 }, |motion| {
        (motion.value() >> 8) as u8
    });
    ui! {
        Button(if selected { "Guardada" } else { "Guardar" }) {
            id: ButtonId(SAVE + index as u64),
            text_color: if progress > 145 { DARK } else { INK },
            background: PILL.mix(ACCENT, progress),
            padding: 8.0,
            rounded: 12.0
        }
    }
}

/// Genre filter row (responsive `row_or_column` stays a
/// builder helper: `ui!` has no registered equivalent).
fn filters(filter: Option<&'static str>) -> View {
    kairux::row_or_column([
        control(ButtonId(10), "Todas", filter.is_none()),
        control(
            ButtonId(11),
            "Ciencia ficción",
            filter == Some("Ciencia ficción"),
        ),
        control(ButtonId(12), "Suspenso", filter == Some("Suspenso")),
        control(ButtonId(13), "Aventura", filter == Some("Aventura")),
    ])
    .gap(5)
}

/// One two-card grid row (dynamic chunking stays in Rust;
/// cards themselves are `ui!` declarations via `App::card`).
fn grid_row(app: &App, theme: &MaterialTheme, pair: &[(usize, &Film)]) -> View {
    let mut cards: Vec<_> = pair
        .iter()
        .map(|&(index, film)| app.card(theme, index, film).flex(1))
        .collect();
    if pair.len() == 1 {
        cards.push(Column::new().flex(1).build());
    }
    kairux::row_or_column(cards).gap(10)
}

fn art(film: &Film, width: usize, height: usize, opacity: u8) -> View {
    RgbImage::new(film.image, 640, 320)
        .expect("fotograma RGB de 640 × 320")
        .cover(width, height)
        .opacity(opacity)
        .build()
        .rounded(13)
}

fn label(
    theme: &MaterialTheme,
    text: impl Into<String>,
    size: f32,
    color: Color,
    weight: FontWeight,
) -> View {
    theme.styled_text(
        text,
        TextStyle::new(size).weight(weight).line_height(1.23),
        color,
    )
}

fn control(id: ButtonId, name: &str, selected: bool) -> View {
    Button::new(name)
        .id(id)
        .text_color(if selected { DARK } else { INK })
        .background(if selected { ACCENT } else { PILL })
        .rounded(12)
        .padding(9)
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn featured_and_detail_entrances_advance_without_changing_saved_movies() {
        let mut app = App::new();
        app.on_click(ButtonId(SAVE));
        app.on_click(ButtonId(4));
        assert_eq!(app.featured, 1);
        assert_eq!(app.film_motion.opacity(), 0);
        assert!(app.tick(Duration::from_millis(135)).changed);
        assert!((1..255).contains(&app.film_motion.opacity()));
        app.on_click(ButtonId(6));
        assert_eq!(app.detail, Some(1));
        assert_eq!(app.screen_motion.opacity(), 0);
        app.tick(Duration::from_millis(270));
        assert_eq!(app.screen_motion.opacity(), 255);
        assert!(app.saved[0]);
        assert!(!app.tick(Duration::from_millis(16)).needs_next_frame);
    }
}
