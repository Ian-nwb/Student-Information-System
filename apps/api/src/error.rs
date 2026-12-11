use actix_web::{HttpResponse, ResponseError, http::StatusCode};

#[derive(Debug)]
pub enum AppError {
    BadRequest(String),
    Unauthorized(&'static str),
    Forbidden(&'static str),
    NotFound,
    Conflict(&'static str),
    TooManyAttempts,
    TooManyRequests,
    Maintenance,
    Internal(String),
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadRequest(m) => f.write_str(m),
            Self::Unauthorized(m) | Self::Forbidden(m) | Self::Conflict(m) => f.write_str(m),
            Self::NotFound => f.write_str("Not found"),
            Self::TooManyAttempts => {
                f.write_str("Too many failed attempts. Try again in 15 minutes.")
            }
            Self::TooManyRequests => f.write_str("Too many requests. Wait a while and try again."),
            Self::Maintenance => f.write_str("The system is under maintenance"),
            Self::Internal(_) => f.write_str("Something went wrong on the server"),
        }
    }
}

impl ResponseError for AppError {
    fn status_code(&self) -> StatusCode {
        match self {
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            Self::Forbidden(_) => StatusCode::FORBIDDEN,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::Conflict(_) => StatusCode::CONFLICT,
            Self::TooManyAttempts | Self::TooManyRequests => StatusCode::TOO_MANY_REQUESTS,
            Self::Maintenance => StatusCode::SERVICE_UNAVAILABLE,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    fn error_response(&self) -> HttpResponse {
        if let Self::Internal(detail) = self {
            log::error!("{detail}");
        }
        HttpResponse::build(self.status_code())
            .json(serde_json::json!({ "error": self.to_string() }))
    }
}

impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        match &e {
            sqlx::Error::RowNotFound => Self::NotFound,
            sqlx::Error::Database(d) if d.is_unique_violation() => {
                Self::Conflict("That record already exists")
            }
            // Deleting a row others still point at.
            sqlx::Error::Database(d)
                if d.is_foreign_key_violation() && d.message().starts_with("update or delete") =>
            {
                Self::Conflict("This is still in use. Remove what depends on it first.")
            }
            sqlx::Error::Database(d) if d.is_foreign_key_violation() => {
                Self::BadRequest("A linked record does not exist".into())
            }
            sqlx::Error::Database(d) if d.is_check_violation() => {
                Self::BadRequest("Some values are not allowed".into())
            }
            _ => Self::Internal(e.to_string()),
        }
    }
}

pub type Result<T> = std::result::Result<T, AppError>;
