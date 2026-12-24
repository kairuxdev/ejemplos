use kairux::prelude::*;

pub(crate) fn app() -> impl Application {
    app! {
        title: "Ejemplo Widgets",
        home: Scaffold {
            background: Colors::BLACK,
            appbar: AppBar {
                background: Colors::RED,
                title: Text("hola"),
            },
            body: Center(
                Text("Hola")
            )
        }
    }
}
