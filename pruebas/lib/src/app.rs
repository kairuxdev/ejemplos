use kairux::{
    ButtonId, State, View,
    app::{AppConfig, Application},
    material::{MaterialApp, MaterialTheme, Scaffold},
    widgets::{Center, Column},
};

const INCREMENT: ButtonId = ButtonId(1);
const RESE: ButtonId = ButtonId(2);

pub(crate) struct App {
    count: State<u32>,
}

impl App {
    pub(crate) fn new() -> Self {
        Self {
            count: State::new(0),
        }
    }
}

impl Application for App {
    fn config(&self) -> std::io::Result<AppConfig> {
        // Preference-only configuration (KCP.01H): no size or
        // scale keys, so the native host resolves the actual
        // surface dimensions and effective density.
        concat!(
            "title = Pruebas\ntheme = light\nfont = roboto\n",
            ""
        )
        .parse()
    }

    fn build(&self, theme: &MaterialTheme) -> View {
        MaterialApp::new(theme).build(|theme| {
            let content = Column::new()
                .spacing(16)
                .child(theme.text(format!("Clics: {}", self.count.get())))
                .child(theme.filled_tonal_button(INCREMENT, "Sumar"))
                 .child(theme.filled_tonal_button(RESE, "Restar"))
                .build();
            Scaffold::new(Center::new(content).build()).app_bar(theme.text("Pruebas"))
        })
    }

    fn on_click(&mut self, id: ButtonId) {
        if id == INCREMENT {
            self.count.update(|count| count.saturating_add(1));
        } 
    }
}
