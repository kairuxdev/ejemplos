use kairux::{prelude::*, widgets::{Center, Text, ViewModifiers}};

pub(crate) fn app() -> impl Application {
    app! {
        title: "Ejemplo Widgets",
        home: Scaffold {
            background: Colors::BLACK,
            appbar: AppBar {
                background: Colors::RED,
                title: Some(Text::new("hola").color(Colors::RED).size(20.0).build()),
                leading: None,
                trailing: None,
                height: None,
                custom: None,
                modifiers: ViewModifiers::default(),
            },
            body: Center::new(Text::new("hola")).build(),
        }
    }
}
