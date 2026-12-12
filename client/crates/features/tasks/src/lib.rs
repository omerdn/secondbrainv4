//! Tasks board and task details (E8.5). The screens are in `ui/slint/features/tasks`.

use client_ui::tasks::{TaskRow, TasksModel};
use slint::{ModelRc, VecModel};

/// Connects the screen to its data. Placeholder rows until the state layer exists (T8.2.5).
pub fn attach(model: &TasksModel<'_>) {
    let rows = ["Görev 1", "Görev 2"].map(|title| TaskRow {
        title: title.into(),
    });
    model.set_rows(ModelRc::new(VecModel::from(Vec::from(rows))));
}
