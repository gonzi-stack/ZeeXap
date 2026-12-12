use zeexap_core::commands::{Event, SqlRequest};
use zeexap_core::sql::{self, QueryResult};

use super::{effective_password, Worker};

impl Worker {
    pub(super) fn run_sql(&mut self, request: SqlRequest) {
        let stack = match self.supervisor.stack() {
            Some(stack) => stack.clone(),
            None => {
                self.console_error("No hay instalacion detectada");
                return;
            }
        };

        let connection = match self.connection_for(&request.connection_id) {
            Some(connection) => connection,
            None => {
                self.console_error("Esa conexion ya no existe");
                return;
            }
        };

        let password = effective_password(&connection, &request.password);
        let result = sql::execute(
            &stack,
            &connection,
            &password,
            &request.database,
            &request.sql,
            request.limit,
        );

        match result {
            Ok(result) => {
                self.console_ok(format!(
                    "Consulta en {}: {}",
                    connection.name,
                    result.summary()
                ));
                self.emit(Event::SqlResult(Box::new(result)));
            }
            Err(error) => {
                self.console_error(format!("Error de SQL: {error}"));
                self.emit(Event::SqlResult(Box::new(QueryResult {
                    message: error.to_string(),
                    ..QueryResult::default()
                })));
            }
        }
    }

    pub(super) fn load_sql_schema(&mut self, request: SqlRequest) {
        let stack = match self.supervisor.stack() {
            Some(stack) => stack.clone(),
            None => return,
        };

        let connection = match self.connection_for(&request.connection_id) {
            Some(connection) => connection,
            None => return,
        };

        let password = effective_password(&connection, &request.password);
        match sql::schema(&stack, &connection, &password, &request.database) {
            Ok(schema) => self.emit(Event::SqlSchema(Box::new(schema))),
            Err(error) => self.console_warn(format!("No pude leer la estructura: {error}")),
        }
    }
}
