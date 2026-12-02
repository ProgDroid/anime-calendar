#![allow(clippy::needless_for_each)]

use utoipa::{
    Modify, OpenApi,
    openapi::{
        RefOr,
        security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
    },
};

use crate::{
    controllers::{
        account::UsageResponse,
        auth::{AuthResponse, ErrorResponse, LoginRequest, RegisterRequest},
        calendar::{
            CalendarOwner, CalendarRequest, CalendarsResponse, PageCalendar, PaginatedResponse,
            PaginationInfo, SharedPageCalendar,
        },
        oauth::{GoogleOAuthRequest, GoogleOAuthResponse},
        public_config::PublicConfig,
        stripe::{BillingInterval, CheckoutRequest, CheckoutResponse, PortalResponse},
        subscription::SubscriptionResponse,
        user::{UpdatePasswordRequest, UpdateUserRequest, UserResponse},
    },
    entity::{
        calendar::Language as EntityLanguage,
        user_settings::{SiteLanguage, Theme, UserSettings},
    },
};

struct BearerAuth;

impl Modify for BearerAuth {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .build(),
                ),
            );
        }
    }
}

/// Gives every response without a description the status code's reason
/// phrase ("OK", "Unauthorized", ...).
///
/// `OpenAPI` 3.1 makes a Response Object's `description` required. utoipa 5
/// emitted `""` for a `responses((status = ..))` entry with none; utoipa 6
/// omits the field instead (`skip_serializing_if = "String::is_empty"`), which
/// redocly rejects as a structural error, so the CI lint step would fail.
/// Filling it here covers every handler, including ones added later.
struct ResponseDescriptions;

impl Modify for ResponseDescriptions {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        for item in openapi.paths.paths.values_mut() {
            let operations = [
                item.get.as_mut(),
                item.put.as_mut(),
                item.post.as_mut(),
                item.delete.as_mut(),
                item.options.as_mut(),
                item.head.as_mut(),
                item.patch.as_mut(),
                item.trace.as_mut(),
                item.query.as_mut(),
            ]
            .into_iter()
            .flatten()
            .chain(item.additional_operations.values_mut());
            for operation in operations {
                for (status, response) in &mut operation.responses.responses {
                    if let RefOr::T(response) = response
                        && response.description.is_empty()
                    {
                        reason_phrase(status).clone_into(&mut response.description);
                    }
                }
            }
        }
    }
}

/// The standard reason phrase for a response key such as `"404"`; `"Response"`
/// for keys that are not a single known status (`"default"`, `"2XX"`).
fn reason_phrase(status: &str) -> &'static str {
    status
        .parse::<u16>()
        .ok()
        .and_then(|code| actix_web::http::StatusCode::from_u16(code).ok())
        .and_then(|code| code.canonical_reason())
        .unwrap_or("Response")
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Anime Calendar API",
        version = "1.0.0",
        description = "REST API for managing anime calendars with Anilist integration",
        license(name = "Proprietary", identifier = "LicenseRef-anime-calendar")
    ),
    servers(
        (url = "/", description = "Same-origin (proxied via Vite/nginx)"),
    ),
    paths(
        // auth
        crate::controllers::auth::login,
        crate::controllers::auth::register,
        crate::controllers::auth::get_current_user,
        crate::controllers::auth::verify_token_endpoint,
        crate::controllers::auth::logout,
        // refresh
        crate::controllers::refresh::refresh,
        // password reset
        crate::controllers::password_reset::forgot_password,
        crate::controllers::password_reset::reset_password,
        // email verification
        crate::controllers::email_verification::verify_email,
        crate::controllers::email_verification::resend_verification,
        // oauth
        crate::controllers::oauth::google_oauth,
        // account (free-tier usage counts)
        crate::controllers::account::get_usage,
        // user
        crate::controllers::user::get_user_details,
        crate::controllers::user::update_user,
        crate::controllers::user::delete_user,
        crate::controllers::user::update_password,
        crate::controllers::user::get_user_settings,
        crate::controllers::user::update_user_settings,
        // calendars
        crate::controllers::calendar::get_calendars,
        crate::controllers::calendar::get_calendar,
        crate::controllers::calendar::put,
        crate::controllers::calendar::delete_calendar,
        crate::controllers::calendar::add_item,
        crate::controllers::calendar::remove_item,
        crate::controllers::calendar::export,
        crate::controllers::calendar::subscribe_feed,
        // items
        crate::controllers::item::get,
        crate::controllers::items::get,
        crate::controllers::items::search,
        // stripe / subscription
        crate::controllers::stripe::create_checkout_session,
        crate::controllers::stripe::create_portal_session,
        crate::controllers::subscription::get_my_subscription,
        // public config
        crate::controllers::public_config::get,
        // sharing (co-editor invitations + member management)
        crate::controllers::sharing::create_invitation,
        crate::controllers::sharing::revoke_invitation,
        crate::controllers::sharing::resend_invitation,
        crate::controllers::sharing::list_members,
        crate::controllers::sharing::remove_editor,
        crate::controllers::sharing::leave_calendar,
        crate::controllers::sharing::preview_invitation,
        crate::controllers::sharing::accept_invitation,
        crate::controllers::sharing::decline_invitation,
    ),
    components(schemas(
        // auth types
        LoginRequest,
        AuthResponse,
        RegisterRequest,
        ErrorResponse,
        // password reset types
        crate::controllers::password_reset::ForgotPasswordRequest,
        crate::controllers::password_reset::ResetPasswordRequest,
        crate::controllers::auth::MessageResponse,
        // email verification types
        crate::controllers::email_verification::VerifyEmailRequest,
        crate::controllers::email_verification::ResendVerificationRequest,
        // oauth types
        GoogleOAuthRequest,
        GoogleOAuthResponse,
        // user types
        UserResponse,
        UpdateUserRequest,
        UpdatePasswordRequest,
        UserSettings,
        Theme,
        SiteLanguage,
        // calendar types
        // PaginationParams is `IntoParams`, not `ToSchema` — registered via
        // `params(PaginationParams)` on each handler that uses it, not in
        // the global schemas list (see feedback_utoipa_schema_patterns).
        CalendarRequest,
        PageCalendar,
        PaginatedResponse,
        PaginationInfo,
        CalendarOwner,
        SharedPageCalendar,
        CalendarsResponse,
        crate::controllers::calendar::AddItemRequest,
        EntityLanguage,
        // account types
        UsageResponse,
        // subscription / stripe types
        BillingInterval,
        CheckoutRequest,
        CheckoutResponse,
        PortalResponse,
        SubscriptionResponse,
        // public config types
        PublicConfig,
        // sharing types
        crate::entity::calendar_invitation::CalendarInvitation,
        crate::entity::calendar_invitation::InvitationStatus,
        crate::services::invitation_service::InvitationPreview,
        crate::controllers::sharing::CreateInvitationRequest,
        crate::controllers::sharing::MemberSummary,
        crate::controllers::sharing::PendingInviteSummary,
        crate::controllers::sharing::MembersResponse,
        crate::controllers::sharing::EmptyOk,
        // common types
        common::calendar::Calendar,
        common::item::Item,
        common::item::Type,
        common::language::Language,
        common::title::Title,
        common::media_cover::MediaCover,
        common::schedule::Schedule,
        common::recommendation::Recommendation,
        common::recommendation::RecommendationMedia,
    )),
    modifiers(&BearerAuth, &ResponseDescriptions),
    tags(
        (name = "auth", description = "Authentication — register, login, token verification"),
        (name = "user", description = "User profile and settings management"),
        (name = "calendars", description = "Calendar CRUD, iCal export, and subscription feeds"),
        (name = "items", description = "Anilist media item search and retrieval"),
        (name = "stripe", description = "Stripe Checkout and billing integration"),
        (name = "subscription", description = "Effective tier / entitlement read endpoints"),
        (name = "config", description = "Public bootstrap configuration for the SPA"),
        (name = "sharing", description = "Co-editor invitations + member management"),
    )
)]
pub struct ApiDoc;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openapi_spec_generates_successfully() {
        let spec = ApiDoc::openapi();
        let json = spec
            .to_pretty_json()
            .expect("OpenAPI spec should serialize to JSON");
        assert!(!json.is_empty(), "OpenAPI spec should not be empty");
    }

    /// `OpenAPI` 3.1 requires `description` on every Response Object; the CI
    /// redocly lint fails without it. See `ResponseDescriptions`.
    #[test]
    fn every_response_has_a_description() {
        let spec: serde_json::Value =
            serde_json::from_str(&ApiDoc::openapi().to_json().unwrap()).unwrap();
        let mut checked = 0;
        let mut missing = Vec::new();
        for (path, item) in spec["paths"].as_object().unwrap() {
            for (method, operation) in item.as_object().unwrap() {
                let Some(responses) = operation["responses"].as_object() else {
                    continue;
                };
                for (status, response) in responses {
                    checked += 1;
                    if response["description"].as_str().is_none_or(str::is_empty) {
                        missing.push(format!("{method} {path} {status}"));
                    }
                }
            }
        }
        assert!(checked > 0, "walked no responses: the spec shape changed");
        assert_eq!(missing, Vec::<String>::new());
    }

    #[test]
    fn reason_phrase_maps_status_keys() {
        assert_eq!(reason_phrase("200"), "OK");
        assert_eq!(reason_phrase("404"), "Not Found");
        assert_eq!(reason_phrase("default"), "Response");
        assert_eq!(reason_phrase("2XX"), "Response");
    }
}
