//! Identity ids, DTOs and input validation.

use kernel::validation::{max_chars, min_chars, non_blank};
use kernel::{FieldError, FieldErrorCode, ValidationErrors};

pub use contracts::identity::{
    AppleNativeRequest, AuthResponse, ChangePasswordRequest, ClientKind, CurrentUser, DateFormat,
    ForgotPasswordRequest, GoogleNativeRequest, LoginRequest, RegisterRequest,
    ResetPasswordRequest, Session, SessionId, SessionInfo, User, UserId, VerifyEmailRequest,
};

use crate::password::{MAX_PASSWORD_CHARS, MIN_PASSWORD_CHARS};

/// Checks a request and turns it into the input the service works with. The request types live in
/// `contracts`, which knows no rules; the trait is local because both sides of the `impl` may not
/// be foreign.
pub trait Validate {
    /// Trimmed, checked input.
    type Valid;

    /// Reports all invalid fields together.
    fn validate(self) -> Result<Self::Valid, ValidationErrors>;
}

/// Longest e-mail address (RFC 5321 path limit).
pub const MAX_EMAIL_CHARS: usize = 254;
/// Longest display name.
pub const MAX_DISPLAY_NAME_CHARS: usize = 100;
/// Longest device label.
pub const MAX_DEVICE_CHARS: usize = 100;

impl Validate for ForgotPasswordRequest {
    type Valid = String;

    /// Trims and length-checks the address. The shape is not checked: an unknown address is
    /// answered exactly like a known one.
    fn validate(self) -> Result<Self::Valid, ValidationErrors> {
        let email = self.email.trim().to_owned();
        let mut errors = ValidationErrors::new();
        errors
            .check(non_blank("email", &email))
            .check(max_chars("email", &email, MAX_EMAIL_CHARS));
        if errors.is_empty() {
            Ok(email)
        } else {
            Err(errors)
        }
    }
}

impl Validate for ChangePasswordRequest {
    type Valid = (String, String);

    /// Checks both fields; the current password is only checked for presence and length.
    fn validate(self) -> Result<Self::Valid, ValidationErrors> {
        let mut errors = ValidationErrors::new();
        errors
            .check(non_blank("current_password", &self.current_password))
            .check(max_chars(
                "current_password",
                &self.current_password,
                MAX_PASSWORD_CHARS,
            ))
            .check(check_password("new_password", &self.new_password));
        if errors.is_empty() {
            Ok((self.current_password, self.new_password))
        } else {
            Err(errors)
        }
    }
}

impl Validate for ResetPasswordRequest {
    type Valid = (String, String);

    /// Checks the new password.
    fn validate(self) -> Result<Self::Valid, ValidationErrors> {
        let mut errors = ValidationErrors::new();
        errors.check(check_password("password", &self.password));
        if errors.is_empty() {
            Ok((self.token, self.password))
        } else {
            Err(errors)
        }
    }
}

impl Validate for GoogleNativeRequest {
    type Valid = crate::oauth::google::GoogleNativeSignIn;

    /// Checks presence and length of each field.
    fn validate(self) -> Result<Self::Valid, ValidationErrors> {
        let device = clean_device(self.device);
        let mut errors = ValidationErrors::new();
        for (field, value, max) in [
            ("code", &self.code, 2048),
            ("code_verifier", &self.code_verifier, 128),
            ("redirect_uri", &self.redirect_uri, 2048),
            ("client_id", &self.client_id, 255),
        ] {
            errors
                .check(non_blank(field, value))
                .check(max_chars(field, value, max));
        }
        // RFC 7636: the verifier is 43–128 characters.
        errors.check(min_chars("code_verifier", &self.code_verifier, 43));
        if let Some(device) = &device {
            errors.check(max_chars("device", device, MAX_DEVICE_CHARS));
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        Ok(crate::oauth::google::GoogleNativeSignIn {
            code: self.code,
            code_verifier: self.code_verifier,
            redirect_uri: self.redirect_uri,
            client_id: self.client_id,
            device,
        })
    }
}

impl Validate for AppleNativeRequest {
    type Valid = crate::oauth::apple::AppleNativeSignIn;

    /// Checks presence and length of each field.
    fn validate(self) -> Result<Self::Valid, ValidationErrors> {
        let device = clean_device(self.device);
        let mut errors = ValidationErrors::new();
        errors
            .check(non_blank("code", &self.code))
            .check(max_chars("code", &self.code, 2048))
            .check(non_blank("client_id", &self.client_id))
            .check(max_chars("client_id", &self.client_id, 255));
        for (field, value) in [
            ("given_name", &self.given_name),
            ("family_name", &self.family_name),
        ] {
            if let Some(value) = value {
                errors.check(max_chars(field, value, MAX_DISPLAY_NAME_CHARS));
            }
        }
        if let Some(device) = &device {
            errors.check(max_chars("device", device, MAX_DEVICE_CHARS));
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        Ok(crate::oauth::apple::AppleNativeSignIn {
            name: crate::oauth::apple::full_name(
                self.given_name.as_deref(),
                self.family_name.as_deref(),
            ),
            code: self.code,
            client_id: self.client_id,
            device,
        })
    }
}

/// Validated registration input.
#[derive(Debug)]
pub struct NewAccount {
    pub email: String,
    pub password: String,
    pub name: AccountName,
    pub device: Option<String>,
}

/// The name of a new account (AK6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountName {
    /// The username the user chose; it is also the shown name.
    Chosen(String),
    /// An older client sent a display name: it stays the shown name, and a free username is
    /// made from it.
    FromDisplayName(String),
}

/// Checks the shape of an e-mail address. Deliverability is proven later by verification
/// (T0.3.3); this only rejects obvious mistakes.
pub fn check_email(field: &str, email: &str) -> Result<(), FieldError> {
    non_blank(field, email)?;
    max_chars(field, email, MAX_EMAIL_CHARS)?;
    let invalid = || FieldError::new(field, FieldErrorCode::Invalid, "must be an e-mail address");
    let (local, domain) = email.split_once('@').ok_or_else(invalid)?;
    let domain_ok = domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains('@');
    let no_spaces = !email.chars().any(char::is_whitespace);
    if local.is_empty() || !domain_ok || !no_spaces {
        return Err(invalid());
    }
    Ok(())
}

fn check_password(field: &str, password: &str) -> Result<(), FieldError> {
    min_chars(field, password, MIN_PASSWORD_CHARS)?;
    max_chars(field, password, MAX_PASSWORD_CHARS)
}

/// Trims an optional label; blank becomes `None`.
fn clean_device(device: Option<String>) -> Option<String> {
    device
        .map(|d| d.trim().to_owned())
        .filter(|d| !d.is_empty())
}

impl Validate for RegisterRequest {
    type Valid = NewAccount;

    /// Validates and normalizes the request (trims e-mail, name and device).
    fn validate(self) -> Result<Self::Valid, ValidationErrors> {
        let email = self.email.trim().to_owned();
        let device = clean_device(self.device);

        let mut errors = ValidationErrors::new();
        errors
            .check(check_email("email", &email))
            .check(check_password("password", &self.password));
        let display_name = self
            .display_name
            .map(|n| n.trim().to_owned())
            .filter(|n| !n.is_empty());
        let name = match (self.username.map(|n| n.trim().to_owned()), display_name) {
            (Some(username), _) => {
                errors.check(crate::username::check("username", &username));
                AccountName::Chosen(username)
            }
            (None, Some(display_name)) => {
                errors.check(max_chars(
                    "display_name",
                    &display_name,
                    MAX_DISPLAY_NAME_CHARS,
                ));
                AccountName::FromDisplayName(display_name)
            }
            (None, None) => {
                errors.check(crate::username::check("username", ""));
                AccountName::Chosen(String::new())
            }
        };
        if let Some(device) = &device {
            errors.check(max_chars("device", device, MAX_DEVICE_CHARS));
        }
        errors.check(crate::legal::check_acceptance(
            "accepted_legal",
            &self.accepted_legal,
        ));
        if !errors.is_empty() {
            return Err(errors);
        }
        Ok(NewAccount {
            email,
            password: self.password,
            name,
            device,
        })
    }
}

/// Validated login input.
#[derive(Debug)]
pub struct Credentials {
    pub email: String,
    pub password: String,
    pub device: Option<String>,
}

impl Validate for LoginRequest {
    type Valid = Credentials;

    /// Only checks lengths: a wrong-looking address simply fails to sign in.
    fn validate(self) -> Result<Self::Valid, ValidationErrors> {
        let email = self.email.trim().to_owned();
        let device = clean_device(self.device);
        let mut errors = ValidationErrors::new();
        errors
            .check(non_blank("email", &email))
            .check(max_chars("email", &email, MAX_EMAIL_CHARS))
            .check(non_blank("password", &self.password))
            .check(max_chars("password", &self.password, MAX_PASSWORD_CHARS));
        if let Some(device) = &device {
            errors.check(max_chars("device", device, MAX_DEVICE_CHARS));
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        Ok(Credentials {
            email,
            password: self.password,
            device,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn register(email: &str, password: &str, name: &str) -> RegisterRequest {
        RegisterRequest {
            email: email.into(),
            password: password.into(),
            username: Some(name.into()),
            display_name: None,
            client: ClientKind::Web,
            device: Some("  ".into()),
            accepted_legal: crate::legal::current_acceptances(),
        }
    }

    fn fields(errors: &ValidationErrors) -> Vec<(&str, FieldErrorCode)> {
        errors
            .errors()
            .iter()
            .map(|e| (e.field.as_str(), e.code))
            .collect()
    }

    #[test]
    fn valid_registration_is_normalized() {
        let account = register("  Ada@Example.test ", "12345678", " Ada ")
            .validate()
            .unwrap();
        assert_eq!(account.email, "Ada@Example.test");
        assert_eq!(account.name, AccountName::Chosen("Ada".into()));
        assert_eq!(account.device, None);
    }

    #[test]
    fn ak6_an_older_client_sends_a_display_name_instead() {
        let mut request = register("a@x.test", "12345678", "ignored");
        request.username = None;
        request.display_name = Some(" Ada Lovelace ".into());
        let account = request.validate().unwrap();
        assert_eq!(
            account.name,
            AccountName::FromDisplayName("Ada Lovelace".into())
        );
        let mut neither = register("a@x.test", "12345678", "ignored");
        neither.username = None;
        neither.display_name = Some("  ".into());
        let err = neither.validate().unwrap_err();
        assert_eq!(fields(&err), [("username", FieldErrorCode::Required)]);
    }

    #[test]
    fn ak6_the_username_rules_apply_at_registration() {
        let err = register("a@x.test", "12345678", "ada lovelace")
            .validate()
            .unwrap_err();
        assert_eq!(fields(&err), [("username", FieldErrorCode::Invalid)]);
        let err = register("a@x.test", "12345678", "ad")
            .validate()
            .unwrap_err();
        assert_eq!(fields(&err), [("username", FieldErrorCode::TooShort)]);
    }

    #[test]
    fn email_shape_is_checked() {
        for bad in [
            "",
            "ada",
            "@x.test",
            "ada@",
            "ada@x",
            "ada@.test",
            "ada@x.",
            "a da@x.test",
            "a@b@x.test",
        ] {
            assert!(check_email("email", bad).is_err(), "{bad:?}");
        }
        for good in [
            "a@x.test",
            "ada.lovelace+tag@mail.example.com",
            "çağrı@örnek.com.tr",
        ] {
            assert!(check_email("email", good).is_ok(), "{good:?}");
        }
    }

    #[test]
    fn password_length_is_counted_in_characters() {
        let err = register("a@x.test", "ğğğğğğğ", "Ada")
            .validate()
            .unwrap_err();
        assert_eq!(fields(&err), [("password", FieldErrorCode::TooShort)]);
        assert!(register("a@x.test", "ğğğğğğğğ", "Ada").validate().is_ok());
        let long = "x".repeat(MAX_PASSWORD_CHARS + 1);
        let err = register("a@x.test", &long, "Ada").validate().unwrap_err();
        assert_eq!(fields(&err), [("password", FieldErrorCode::TooLong)]);
    }

    #[test]
    fn all_field_errors_are_reported_together() {
        let err = register("nope", "short", "  ").validate().unwrap_err();
        assert_eq!(
            fields(&err),
            [
                ("email", FieldErrorCode::Invalid),
                ("password", FieldErrorCode::TooShort),
                ("username", FieldErrorCode::Required),
            ]
        );
    }

    #[test]
    fn login_only_checks_presence_and_length() {
        let ok = LoginRequest {
            email: " whatever ".into(),
            password: "x".into(),
            client: ClientKind::Native,
            device: Some(" iPhone ".into()),
        }
        .validate()
        .unwrap();
        assert_eq!(ok.email, "whatever");
        assert_eq!(ok.device.as_deref(), Some("iPhone"));
    }
}
