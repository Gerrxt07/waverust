use std::{cell::Cell, rc::Rc};
use wxdragon::prelude::*;

fn main() {
    let dark = std::env::args().any(|arg| arg == "--dark");
    wxdragon::main(move |_| {
        use wxdragon::appearance::Appearance;
        let appearance = wxdragon::set_appearance(if dark {
            Appearance::Dark
        } else {
            Appearance::Light
        });
        eprintln!("wxWidgets appearance: {appearance:?}");
        let frame = Frame::builder()
            .with_title("WaveRust · wxDragon test")
            .with_size(Size::new(880, 480))
            .build();
        let file = Menu::builder().append_item(1_001, "Close", "").build();
        let edit = Menu::builder()
            .append_item(1_002, "Show editor", "")
            .build();
        frame.set_menu_bar(
            MenuBar::builder()
                .append(file, "File")
                .append(edit, "Edit")
                .build(),
        );
        let status = frame.create_status_bar(2, 0, -1, "Status");
        status.set_status_widths(&[-1, 150]);
        status.set_status_text("Drop a file onto the canvas", 0);
        status.set_status_text("wxDragon 0.9.25", 1);

        let tabs = Notebook::builder(&frame).build();
        let panel = Panel::builder(&tabs).build();
        let sample_page = Panel::builder(&tabs).build();
        let sample_tools = BoxSizer::builder(Orientation::Horizontal).build();
        for name in ["Kick", "Snare", "Hat"] {
            let drum = Button::builder(&sample_page).with_label(name).build();
            drum.on_click(move |_| status.set_status_text(name, 0));
            sample_tools.add(&drum, 0, SizerFlag::All, 8);
        }
        sample_page.set_sizer(sample_tools, true);
        tabs.add_page(&panel, "Editor", true, None);
        tabs.add_page(&sample_page, "Beat Maker", false, None);
        frame.on_menu(move |event| match event.get_id() {
            1_001 => frame.close(false),
            1_002 => {
                tabs.set_selection(0);
            }
            _ => {}
        });
        panel.set_background_style(BackgroundStyle::Paint);
        let location = Rc::new(Cell::new(120));
        let paint_location = location.clone();
        let paint_panel = panel.clone();
        panel.on_paint(move |_| {
            let dc = AutoBufferedPaintDC::new(&paint_panel);
            dc.set_background(if dark {
                Colour::rgb(47, 51, 60)
            } else {
                Colour::rgb(244, 246, 249)
            });
            dc.clear();
            dc.set_pen(
                if dark {
                    Colour::rgb(99, 108, 126)
                } else {
                    Colour::rgb(194, 205, 220)
                },
                1,
                PenStyle::Solid,
            );
            for x in (24..850).step_by(36) {
                dc.draw_line(x, 24, x, 360);
            }
            dc.set_pen(
                if dark {
                    Colour::rgb(168, 198, 229)
                } else {
                    Colour::rgb(54, 95, 143)
                },
                1,
                PenStyle::Solid,
            );
            for x in 24..830 {
                let peak =
                    (40.0 * (x as f32 * 0.083).sin().abs() * (x as f32 * 0.019).cos().abs()) as i32;
                dc.draw_line(x, 165 - peak, x, 165 + peak);
            }
            dc.set_pen(Colour::rgb(188, 74, 65), 2, PenStyle::Solid);
            let x = paint_location.get();
            dc.draw_line(x, 24, x, 360);
        });
        let drop_panel = panel.clone();
        let _drop_target = FileDropTarget::builder(&panel)
            .with_on_drop_files(move |files, x, y| {
                location.set(x);
                status.set_status_text(&format!("{} file(s) at {x}, {y}", files.len()), 0);
                drop_panel.refresh(false, None);
                true
            })
            .build();

        let sizer = BoxSizer::builder(Orientation::Vertical).build();
        sizer.add(&tabs, 1, SizerFlag::Expand, 0);
        frame.set_sizer(sizer, true);
        frame.centre();
        frame.show(true);
    })
    .expect("initialize wxWidgets");
}
