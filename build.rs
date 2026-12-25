fn main() {
    winresource::WindowsResource::new()
        .set_icon("assets/AppIcon.ico")
        .compile()
        .unwrap();
}
