use zeexap_core::commands::Command;

use crate::app::ZeexapApp;

impl ZeexapApp {
    pub(crate) fn sql_request(&self) -> zeexap_core::commands::SqlRequest {
        zeexap_core::commands::SqlRequest {
            connection_id: self.view.sql_connection_id.clone().unwrap_or_default(),
            database: self.view.sql_database.clone(),
            sql: self.view.sql_text.clone(),
            password: self.view.sql_password.clone(),
            limit: crate::ui::sql::RESULT_LIMIT,
        }
    }

    pub(crate) fn run_sql(&mut self) {
        if self.view.sql_connection_id.is_none() {
            self.view.notify(zeexap_core::commands::Notice::error(
                "Elige una conexion antes de ejecutar",
            ));
            return;
        }

        let sql = self.view.sql_text.trim().to_string();
        if sql.is_empty() {
            return;
        }

        self.view.sql_history.retain(|entry| entry != &sql);
        self.view.sql_history.insert(0, sql);
        self.view.sql_history.truncate(20);
        self.view.sql_editor.collapsed = true;
        self.view.sql_editor.hidden = true;

        self.bridge
            .send(Command::RunSql(Box::new(self.sql_request())));
    }

    pub(crate) fn refresh_sql_schema(&mut self) {
        if self.view.sql_connection_id.is_none() {
            return;
        }

        self.bridge
            .send(Command::LoadSqlSchema(Box::new(self.sql_request())));
    }

    pub(crate) fn export_sql_csv(&mut self) {
        let result = match self.view.sql_result.as_ref() {
            Some(result) => result,
            None => return,
        };

        let target = rfd::FileDialog::new()
            .set_title("Guardar resultado como CSV")
            .set_file_name("resultado.csv")
            .save_file();

        let path = match target {
            Some(path) => path,
            None => return,
        };

        match zeexap_core::fsutil::atomic_write(&path, &result.to_csv()) {
            Ok(()) => self
                .view
                .notify(zeexap_core::commands::Notice::success(format!(
                    "CSV guardado en {}",
                    path.display()
                ))),
            Err(error) => self
                .view
                .notify(zeexap_core::commands::Notice::error(error.to_string())),
        }
    }

    pub(crate) fn apply_sql_result(&mut self, result: zeexap_core::sql::QueryResult) {
        if result.message.to_lowercase().contains("error") && result.columns.is_empty() {
            self.view
                .notify(zeexap_core::commands::Notice::error(result.message.clone()));
        }

        self.view.sql_result = Some(result);
    }
}
