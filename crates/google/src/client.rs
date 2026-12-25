//! Authenticated access to the Calendar API for one signed-in account.

use chrono::{DateTime, Utc};
use reqwest::Method;
use reqwest::header::IF_MATCH;
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::Mutex;
use url::Url;

use crate::Permission;
use crate::auth::{self, AuthError};
use crate::config::{ClientConfig, Endpoints};

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    /// HTTP 410: Google no longer accepts the stored sync token. The caller must discard
    /// what it has for that collection and list it again from scratch.
    #[error("the sync token is no longer valid")]
    SyncTokenInvalid,
    /// HTTP 412: the event was changed elsewhere since the copy the edit was based on. The
    /// caller must fetch it again and let the user decide.
    #[error("the event was changed elsewhere in the meantime")]
    Changed,
    /// HTTP 404 or 410 on a write: the event (or its calendar) no longer exists.
    #[error("the event no longer exists")]
    Gone,
    #[error(transparent)]
    Auth(#[from] AuthError),
    #[error("Google returned HTTP {status}: {body}")]
    Status { status: u16, body: String },
    #[error("network error: {0}")]
    Http(#[from] reqwest::Error),
}

impl ApiError {
    /// Whether trying again later may succeed: Google could not be reached, was busy
    /// (HTTP 429) or failed (HTTP 5xx). A refusal, such as a permission taken back, is
    /// not.
    pub fn is_transient(&self) -> bool {
        let busy = |status: &u16| *status == 429 || (500..600).contains(status);
        match self {
            ApiError::Http(_) | ApiError::Auth(AuthError::Http(_)) => true,
            // Also when it is the sign-in's renewal that Google could not answer.
            ApiError::Status { status, .. }
            | ApiError::Auth(AuthError::Rejected { status, .. }) => busy(status),
            _ => false,
        }
    }
}

/// Someone who can be invited: a contact of the account, someone it has written to, or
/// a colleague from its organisation's directory.
#[derive(Debug, Clone, PartialEq)]
pub struct Person {
    /// The person's name, or empty if Google has none.
    pub name: String,
    pub email: String,
    /// Where their own profile picture is, if they have one. Google's drawn letter for
    /// people without one is left out: the app draws its own.
    pub photo: Option<String>,
}

/// The address of a person's own picture in a People API answer, if they have one.
fn photo_in(person: &Value) -> Option<String> {
    let photos = person["photos"].as_array()?;
    let own = |photo: &&Value| photo["default"].as_bool() != Some(true);
    // The primary one first, as Google shows it.
    let primary = photos
        .iter()
        .filter(own)
        .find(|photo| photo["metadata"]["primary"].as_bool() == Some(true));
    let photo = primary.or_else(|| photos.iter().find(own))?;
    photo["url"].as_str().map(str::to_owned)
}

/// The largest picture the app downloads. A profile picture of the size asked for is a
/// few kilobytes; the address comes from other people's profiles, so it is not trusted.
const MAX_PICTURE_BYTES: usize = 1 << 20;

/// Whether a picture's address is one of Google's picture servers (`lh3`, `lh4`, ...
/// `.googleusercontent.com`, where the People API's pictures are), over HTTPS on its
/// usual port. The app talks to Google only, and the address comes from data other
/// people control; other services under `googleusercontent.com` (scripts, sites) are
/// not picture servers and are not asked.
pub fn picture_address_allowed(address: &str) -> bool {
    let Ok(url) = Url::parse(address) else {
        return false;
    };
    let picture_server = url.host_str().is_some_and(|host| {
        host.strip_suffix(".googleusercontent.com")
            .and_then(|name| name.strip_prefix("lh"))
            .is_some_and(|number| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
    });
    url.scheme() == "https" && url.port().is_none() && picture_server
}

/// The most redirects a picture's download follows, each to one of Google's picture
/// servers too.
const MAX_PICTURE_REDIRECTS: usize = 3;

/// The connection pictures are downloaded with. It follows a redirect only to another of
/// Google's picture servers (see `picture_address_allowed`): the first address is
/// checked before asking, and an answer must not lead the app anywhere else, to a
/// computer on the user's network for example, or away from HTTPS.
///
/// An error if the connection cannot be made: then no pictures are fetched, rather than
/// through a connection that follows redirects anywhere.
pub fn picture_http_client(
    connect_timeout: std::time::Duration,
    timeout: std::time::Duration,
) -> Result<reqwest::Client, reqwest::Error> {
    let redirects = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() <= MAX_PICTURE_REDIRECTS
            && picture_address_allowed(attempt.url().as_str())
        {
            attempt.follow()
        } else {
            attempt.stop()
        }
    });
    reqwest::Client::builder()
        .connect_timeout(connect_timeout)
        .timeout(timeout)
        .redirect(redirects)
        .build()
}

/// Downloads a profile picture, asking for it at `size` pixels. Pictures are public at
/// their address, so no sign-in goes with the request. Anything but one of Google's
/// picture servers is refused (see `picture_address_allowed`), and so is an answer
/// larger than a picture can be. `http` should be a `picture_http_client`, which keeps
/// redirects to Google's picture servers as well.
pub async fn download_picture(
    http: &reqwest::Client,
    address: &str,
    size: u32,
) -> Result<Vec<u8>, ApiError> {
    if !picture_address_allowed(address) {
        return Err(ApiError::Status {
            status: 0,
            body: "not an address of Google's picture servers".into(),
        });
    }
    fetch_picture(http, address, size).await
}

async fn fetch_picture(
    http: &reqwest::Client,
    address: &str,
    size: u32,
) -> Result<Vec<u8>, ApiError> {
    let mut url = Url::parse(address).map_err(|_| ApiError::Status {
        status: 0,
        body: "not a valid address".into(),
    })?;
    // Google's documented way to ask for a size.
    url.query_pairs_mut().append_pair("sz", &size.to_string());
    // Only the formats the app decodes; Google's servers can also send others.
    let accept = "image/jpeg,image/png";
    let mut response = http
        .get(url)
        .header(reqwest::header::ACCEPT, accept)
        .send()
        .await?;
    let status = response.status();
    if !status.is_success() {
        return Err(ApiError::Status {
            status: status.as_u16(),
            body: String::new(),
        });
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if bytes.len() + chunk.len() > MAX_PICTURE_BYTES {
            return Err(ApiError::Status {
                status: status.as_u16(),
                body: "the picture is too large".into(),
            });
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// The people in one answer of the People API's searches.
fn people_in(answer: &Value) -> Vec<Person> {
    // Contact searches wrap each person in a result; the directory lists them bare.
    let wrapped = answer["results"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|result| &result["person"]);
    let bare = answer["people"].as_array().into_iter().flatten();
    let mut people = Vec::new();
    for person in wrapped.chain(bare) {
        let name = person["names"][0]["displayName"].as_str().unwrap_or("");
        let addresses = person["emailAddresses"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        for address in addresses {
            if let Some(email) = address["value"].as_str() {
                // The picture is the one of the record's own address. Another address on
                // the same record may be an account of its own with a picture of its own
                // (someone's private address on their directory profile): it gets a
                // letter rather than a picture that is not its own.
                let own_address =
                    addresses.len() == 1 || address["metadata"]["primary"].as_bool() == Some(true);
                people.push(Person {
                    name: name.to_owned(),
                    email: email.to_owned(),
                    photo: own_address.then(|| photo_in(person)).flatten(),
                });
            }
        }
    }
    people
}

/// The few of the account's Google Calendar settings the app takes over, once, when
/// the first account is added: the web shows them that way to the same person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UserSettings {
    /// The first day of the week, counted from Monday (0) to Sunday (6).
    pub week_start: Option<u32>,
    pub twelve_hour: Option<bool>,
}

impl UserSettings {
    /// Reads the items of `settings.list` (`{"id": …, "value": …}`). Google counts
    /// `weekStart` from Sunday ("0"); anything unknown is left out.
    pub fn from_items(items: &[Value]) -> Self {
        let mut settings = UserSettings::default();
        for item in items {
            let value = item.get("value").and_then(Value::as_str);
            match (item.get("id").and_then(Value::as_str), value) {
                (Some("weekStart"), Some(day)) => {
                    settings.week_start = day
                        .parse::<u32>()
                        .ok()
                        .filter(|day| *day < 7)
                        .map(|day| (day + 6) % 7);
                }
                (Some("format24HourTime"), Some("true")) => settings.twelve_hour = Some(false),
                (Some("format24HourTime"), Some("false")) => settings.twelve_hour = Some(true),
                _ => {}
            }
        }
        settings
    }
}

/// Every item of a collection, plus the token to ask only for changes next time.
#[derive(Debug)]
pub struct Listing {
    /// Raw resources, kept as JSON so the store can save fields the app does not read yet.
    pub items: Vec<Value>,
    pub sync_token: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    #[serde(default)]
    items: Vec<Value>,
    next_page_token: Option<String>,
    next_sync_token: Option<String>,
}

struct Access {
    token: String,
    expires_at: DateTime<Utc>,
    /// What the account lets the app do, if Google said so with the token.
    scopes: Option<Vec<String>>,
}

pub struct GoogleClient {
    http: reqwest::Client,
    config: ClientConfig,
    endpoints: Endpoints,
    refresh_token: String,
    access: Mutex<Option<Access>>,
    /// The People API's collections Google has been told to get its search of ready.
    /// Each is told once: a picture lookup asks one collection, and must not keep the
    /// others from being told before the first suggestions.
    people_ready: std::sync::Mutex<Vec<Permission>>,
}

impl GoogleClient {
    pub fn new(
        http: reqwest::Client,
        config: ClientConfig,
        endpoints: Endpoints,
        refresh_token: String,
    ) -> Self {
        Self {
            http,
            config,
            endpoints,
            refresh_token,
            access: Mutex::new(None),
            people_ready: Default::default(),
        }
    }

    /// Reuses the access token from a sign-in that has just completed, saving one refresh.
    pub fn with_access_token(
        self,
        token: String,
        expires_at: DateTime<Utc>,
        scopes: Option<Vec<String>>,
    ) -> Self {
        Self {
            access: Mutex::new(Some(Access {
                token,
                expires_at,
                scopes,
            })),
            ..self
        }
    }

    /// What the account lets the app do, as Google said when it last handed out an
    /// access token. `None` before the first request, or if Google did not say.
    pub async fn granted_scopes(&self) -> Option<Vec<String>> {
        self.access.lock().await.as_ref()?.scopes.clone()
    }

    /// The account's address, which is also the ID of its primary calendar.
    pub async fn account_email(&self) -> Result<String, ApiError> {
        #[derive(Deserialize)]
        struct Calendar {
            id: String,
        }
        let calendar: Calendar = self.get(&["calendars", "primary"], &[]).await?;
        Ok(calendar.id)
    }

    /// The account's calendar list: everything, or only changes since `sync_token`.
    pub async fn list_calendars(&self, sync_token: Option<&str>) -> Result<Listing, ApiError> {
        self.list(
            &["users", "me", "calendarList"],
            &[("maxResults", "250")],
            sync_token,
            &|_| (),
        )
        .await
    }

    /// The account's settings in Google Calendar (week start, clock, ...).
    pub async fn user_settings(&self) -> Result<UserSettings, ApiError> {
        let listing = self
            .list(&["users", "me", "settings"], &[], None, &|_| ())
            .await?;
        Ok(UserSettings::from_items(&listing.items))
    }

    /// A calendar's events: everything, or only changes since `sync_token`.
    ///
    /// Series are returned as one master event plus its changed occurrences rather than
    /// expanded, so the result stays small and a sync token can be used. The parameters must
    /// be identical on every call for the token to remain valid.
    ///
    /// A large calendar arrives in many pages; `fetched` is told after each how many
    /// events have come so far, for showing that something is happening.
    pub async fn list_events(
        &self,
        calendar_id: &str,
        sync_token: Option<&str>,
        fetched: &dyn Fn(usize),
    ) -> Result<Listing, ApiError> {
        self.list(
            &["calendars", calendar_id, "events"],
            &[("maxResults", "2500"), ("singleEvents", "false")],
            sync_token,
            fetched,
        )
        .await
    }

    async fn list(
        &self,
        path: &[&str],
        params: &[(&str, &str)],
        sync_token: Option<&str>,
        fetched: &dyn Fn(usize),
    ) -> Result<Listing, ApiError> {
        let mut items = Vec::new();
        let mut page_token: Option<String> = None;
        loop {
            let mut query = params.to_vec();
            if let Some(token) = sync_token {
                query.push(("syncToken", token));
            }
            if let Some(token) = &page_token {
                query.push(("pageToken", token));
            }
            let page: Page = self.get(path, &query).await?;
            items.extend(page.items);
            fetched(items.len());
            match page.next_page_token {
                Some(next) => page_token = Some(next),
                // The sync token arrives only on the last page.
                None => {
                    return Ok(Listing {
                        items,
                        sync_token: page.next_sync_token,
                    });
                }
            }
        }
    }

    /// Creates an event from the given resource and returns it as Google stored it.
    /// With `notify`, Google e-mails an invitation to the event's guests.
    pub async fn insert_event(
        &self,
        calendar_id: &str,
        event: &Value,
        notify: bool,
    ) -> Result<Value, ApiError> {
        let response = self
            .send(
                Method::POST,
                &["calendars", calendar_id, "events"],
                send_updates(notify),
                Some(event),
                None,
            )
            .await
            .map_err(gone_if_missing)?;
        Ok(response.json().await?)
    }

    /// Changes the given fields of an event and returns the event as Google stored it.
    ///
    /// With `etag`, the change is made only if the event still is the version the caller
    /// has; otherwise the result is [`ApiError::Changed`] and nothing is modified. With
    /// `notify`, Google e-mails the event's guests about the change.
    pub async fn patch_event(
        &self,
        calendar_id: &str,
        event_id: &str,
        changes: &Value,
        etag: Option<&str>,
        notify: bool,
    ) -> Result<Value, ApiError> {
        let response = self
            .send(
                Method::PATCH,
                &["calendars", calendar_id, "events", event_id],
                send_updates(notify),
                Some(changes),
                etag,
            )
            .await
            .map_err(gone_if_missing)?;
        Ok(response.json().await?)
    }

    /// One event as Google has it now. One that is gone is reported as
    /// [`ApiError::Gone`].
    pub async fn get_event(&self, calendar_id: &str, event_id: &str) -> Result<Value, ApiError> {
        let response = self
            .send(
                Method::GET,
                &["calendars", calendar_id, "events", event_id],
                &[],
                None,
                None,
            )
            .await
            .map_err(gone_if_missing)?;
        Ok(response.json().await?)
    }

    /// Moves an event (a whole series, if it is one) to another calendar of the same
    /// account, which makes that calendar its organiser; returns the event as it is
    /// then. With `notify`, Google tells the guests; without, it is told to tell nobody
    /// (left unsaid, it e-mails guests outside Google).
    pub async fn move_event(
        &self,
        calendar_id: &str,
        event_id: &str,
        destination: &str,
        notify: bool,
    ) -> Result<Value, ApiError> {
        let updates = if notify { "all" } else { "none" };
        let response = self
            .send(
                Method::POST,
                &["calendars", calendar_id, "events", event_id, "move"],
                &[("destination", destination), ("sendUpdates", updates)],
                None,
                None,
            )
            .await
            .map_err(gone_if_missing)?;
        Ok(response.json().await?)
    }

    /// Deletes an event. An event that is already gone is reported as [`ApiError::Gone`],
    /// which a caller wanting it deleted can treat as success. With `notify`, Google
    /// e-mails the event's guests that it was cancelled.
    pub async fn delete_event(
        &self,
        calendar_id: &str,
        event_id: &str,
        etag: Option<&str>,
        notify: bool,
    ) -> Result<(), ApiError> {
        self.send(
            Method::DELETE,
            &["calendars", calendar_id, "events", event_id],
            send_updates(notify),
            None,
            etag,
        )
        .await
        .map_err(gone_if_missing)?;
        Ok(())
    }

    /// Adds a calendar to the account's list (subscribes to it): a colleague's, by
    /// their address, or any other by its identifier. A calendar the account may not
    /// see, or that does not exist, is reported as [`ApiError::Gone`]; Google does not
    /// tell the two apart.
    pub async fn subscribe_calendar(&self, calendar_id: &str) -> Result<(), ApiError> {
        self.send(
            Method::POST,
            &["users", "me", "calendarList"],
            &[],
            Some(&serde_json::json!({ "id": calendar_id })),
            None,
        )
        .await
        .map_err(gone_if_missing)?;
        Ok(())
    }

    /// Makes a new calendar owned by the account; Google puts it on the account's list.
    /// Returns its identifier.
    pub async fn create_calendar(&self, name: &str, time_zone: &str) -> Result<String, ApiError> {
        #[derive(Deserialize)]
        struct Created {
            id: String,
        }
        let body = serde_json::json!({ "summary": name, "timeZone": time_zone });
        let created: Created = self
            .send(Method::POST, &["calendars"], &[], Some(&body), None)
            .await?
            .json()
            .await?;
        Ok(created.id)
    }

    /// Gives a calendar the account owns a new name, for everyone who sees it.
    pub async fn rename_calendar(&self, calendar_id: &str, name: &str) -> Result<(), ApiError> {
        let body = serde_json::json!({ "summary": name });
        self.send(
            Method::PATCH,
            &["calendars", calendar_id],
            &[],
            Some(&body),
            None,
        )
        .await
        .map_err(gone_if_missing)?;
        Ok(())
    }

    /// Gives a calendar a name of the account's own, which only it sees (the calendar
    /// list's `summaryOverride`).
    pub async fn set_calendar_own_name(
        &self,
        calendar_id: &str,
        name: &str,
    ) -> Result<(), ApiError> {
        let body = serde_json::json!({ "summaryOverride": name });
        self.send(
            Method::PATCH,
            &["users", "me", "calendarList", calendar_id],
            &[],
            Some(&body),
            None,
        )
        .await
        .map_err(gone_if_missing)?;
        Ok(())
    }

    /// Sets the colour the account sees a calendar in: one of Google's 24 calendar
    /// colours, by its `colorId`.
    pub async fn set_calendar_color(
        &self,
        calendar_id: &str,
        color_id: u32,
    ) -> Result<(), ApiError> {
        let body = serde_json::json!({ "colorId": color_id.to_string() });
        self.send(
            Method::PATCH,
            &["users", "me", "calendarList", calendar_id],
            &[],
            Some(&body),
            None,
        )
        .await
        .map_err(gone_if_missing)?;
        Ok(())
    }

    /// Deletes a calendar the account owns, with all its events, for everyone. One that
    /// is gone already is reported as [`ApiError::Gone`].
    pub async fn delete_calendar(&self, calendar_id: &str) -> Result<(), ApiError> {
        self.send(Method::DELETE, &["calendars", calendar_id], &[], None, None)
            .await
            .map_err(gone_if_missing)?;
        Ok(())
    }

    /// Takes a calendar off the account's list. The calendar itself is not touched.
    /// One that is not on the list is reported as [`ApiError::Gone`].
    pub async fn unsubscribe_calendar(&self, calendar_id: &str) -> Result<(), ApiError> {
        self.send(
            Method::DELETE,
            &["users", "me", "calendarList", calendar_id],
            &[],
            None,
            None,
        )
        .await
        .map_err(gone_if_missing)?;
        Ok(())
    }

    /// The occurrences of a series between two instants, each as an event of its own
    /// (with its own identifier, which is what deleting one occurrence needs).
    pub async fn instances(
        &self,
        calendar_id: &str,
        series_id: &str,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
    ) -> Result<Vec<Value>, ApiError> {
        let (from, to) = (from.to_rfc3339(), to.to_rfc3339());
        let listing = self
            .list(
                &["calendars", calendar_id, "events", series_id, "instances"],
                &[("timeMin", &from), ("timeMax", &to), ("maxResults", "250")],
                None,
                &|_| (),
            )
            .await
            .map_err(gone_if_missing)?;
        Ok(listing.items)
    }

    /// People whose name or address starts with `query`, for suggesting guests: from
    /// the account's contacts, the people it has written to, and its organisation's
    /// directory, in that order, each address once. An empty `query` finds nobody; it
    /// only tells Google to get its search ready, which Google asks for before the
    /// first search.
    ///
    /// Only the `sources` the account has given are asked. One that then cannot be
    /// asked after all (an ordinary account has no directory) is left out. Only if none
    /// answers is that an error: the permission was taken back, or the People API is
    /// not enabled for the sign-in key.
    pub async fn search_people(
        &self,
        query: &str,
        sources: &[Permission],
    ) -> Result<Vec<Person>, ApiError> {
        let contacts = [
            ("query", query),
            ("readMask", "names,emailAddresses,photos"),
            ("pageSize", "10"),
        ];
        // The search of other contacts takes no pictures: asking for them is refused.
        let other = [
            ("query", query),
            ("readMask", "names,emailAddresses"),
            ("pageSize", "10"),
        ];
        let directory = [
            ("query", query),
            ("readMask", "names,emailAddresses,photos"),
            ("pageSize", "10"),
            ("sources", "DIRECTORY_SOURCE_TYPE_DOMAIN_PROFILE"),
        ];
        type Parameters<'a> = &'a [(&'a str, &'a str)];
        let searches: [(Permission, &str, Parameters); 3] = [
            (Permission::Contacts, "people:searchContacts", &contacts),
            (Permission::OtherContacts, "otherContacts:search", &other),
            (
                Permission::Directory,
                "people:searchDirectoryPeople",
                &directory,
            ),
        ];
        // Google searches contacts in a copy it prepares on request: without this
        // first, empty search it may answer from an old copy, without contacts added
        // since. Once for each collection and connection; if it fails, the search says
        // why.
        if !query.is_empty() {
            let unready: Vec<Permission> = {
                let mut ready = self.people_ready.lock().unwrap_or_else(|e| e.into_inner());
                let unready: Vec<Permission> = sources
                    .iter()
                    .copied()
                    .filter(|source| !ready.contains(source))
                    .collect();
                ready.extend(&unready);
                unready
            };
            if !unready.is_empty() {
                let _ = Box::pin(self.search_people("", &unready)).await;
            }
        }
        let mut people: Vec<Person> = Vec::new();
        let (mut failure, mut answered) = (None, false);
        for (source, path, parameters) in searches {
            // The directory has no "get ready" request.
            let nothing_to_ask = query.is_empty() && source == Permission::Directory;
            if nothing_to_ask || !sources.contains(&source) {
                continue;
            }
            let api = &self.endpoints.people_api;
            let answer = self
                .send_to(api, Method::GET, &[path], parameters, None, None)
                .await;
            match answer {
                Ok(response) => {
                    answered = true;
                    for person in people_in(&response.json::<Value>().await?) {
                        let known = people
                            .iter_mut()
                            .find(|other| other.email.eq_ignore_ascii_case(&person.email));
                        match known {
                            // Found earlier where Google gives no picture (other
                            // contacts): the first keeps its place, with this picture.
                            Some(known) => {
                                if known.photo.is_none() {
                                    known.photo = person.photo;
                                }
                            }
                            None => people.push(person),
                        }
                    }
                }
                Err(error) => failure = failure.or(Some(error)),
            }
        }
        match failure {
            Some(error) if !answered => Err(error),
            _ => Ok(people),
        }
    }

    /// The address of the picture of the person with the e-mail address `email`, if
    /// the account knows them with one: from its contacts or its organisation's
    /// directory, as far as `sources` allows. Other contacts have no pictures in the
    /// People API. A source that refuses is passed over; one that could not be reached
    /// or was busy is an error, so that the caller can try again later rather than
    /// take the person for one without a picture.
    pub async fn find_photo(
        &self,
        email: &str,
        sources: &[Permission],
    ) -> Result<Option<String>, ApiError> {
        for source in [Permission::Contacts, Permission::Directory] {
            if !sources.contains(&source) {
                continue;
            }
            let people = match self.search_people(email, &[source]).await {
                Ok(people) => people,
                Err(error) if error.is_transient() => return Err(error),
                Err(_) => continue,
            };
            let photo = people
                .into_iter()
                .find(|person| person.email.eq_ignore_ascii_case(email) && person.photo.is_some())
                .and_then(|person| person.photo);
            if photo.is_some() {
                return Ok(photo);
            }
        }
        Ok(None)
    }

    /// The address of the signed-in account's own picture, if it has one. Needs the
    /// `Profile` permission.
    pub async fn own_photo(&self) -> Result<Option<String>, ApiError> {
        let api = &self.endpoints.people_api;
        let response = self
            .send_to(
                api,
                Method::GET,
                &["people", "me"],
                &[("personFields", "photos")],
                None,
                None,
            )
            .await?;
        Ok(photo_in(&response.json::<Value>().await?))
    }

    async fn get<T: serde::de::DeserializeOwned>(
        &self,
        path: &[&str],
        query: &[(&str, &str)],
    ) -> Result<T, ApiError> {
        let response = self
            .send(Method::GET, path, query, None, None)
            .await
            .map_err(|error| match error {
                ApiError::Status { status: 410, .. } => ApiError::SyncTokenInvalid,
                other => other,
            })?;
        Ok(response.json().await?)
    }

    /// Sends one request to the Calendar API and returns the response if it succeeded.
    async fn send(
        &self,
        method: Method,
        path: &[&str],
        query: &[(&str, &str)],
        body: Option<&Value>,
        if_match: Option<&str>,
    ) -> Result<reqwest::Response, ApiError> {
        let api = &self.endpoints.calendar_api;
        self.send_to(api, method, path, query, body, if_match).await
    }

    /// Sends one request to one of Google's APIs, as the signed-in account.
    async fn send_to(
        &self,
        api: &str,
        method: Method,
        path: &[&str],
        query: &[(&str, &str)],
        body: Option<&Value>,
        if_match: Option<&str>,
    ) -> Result<reqwest::Response, ApiError> {
        let mut url = Url::parse(api).expect("the API address must be a valid URL");
        // Calendar IDs contain characters such as `@` and `#`; pushing segments encodes them.
        url.path_segments_mut()
            .expect("the API address must be a base URL")
            .extend(path);

        let mut retried = false;
        loop {
            let token = self.access_token().await?;
            let mut request = self
                .http
                .request(method.clone(), url.clone())
                .query(query)
                .bearer_auth(token);
            if let Some(body) = body {
                request = request.json(body);
            }
            if let Some(etag) = if_match {
                request = request.header(IF_MATCH, etag);
            }
            let response = request.send().await?;
            let status = response.status();
            if status.is_success() {
                return Ok(response);
            }
            if status.as_u16() == 401 && !retried {
                // The token was revoked or expired early: fetch a new one and try once more.
                retried = true;
                *self.access.lock().await = None;
                continue;
            }
            if status.as_u16() == 412 {
                return Err(ApiError::Changed);
            }
            let body = response.text().await.unwrap_or_default();
            return Err(ApiError::Status {
                status: status.as_u16(),
                body,
            });
        }
    }

    async fn access_token(&self) -> Result<String, AuthError> {
        let mut access = self.access.lock().await;
        if let Some(current) = access.as_ref()
            && current.expires_at > Utc::now()
        {
            return Ok(current.token.clone());
        }
        let fresh = auth::refresh(
            &self.http,
            &self.config,
            &self.endpoints,
            &self.refresh_token,
        )
        .await?;
        let token = fresh.access_token.clone();
        *access = Some(Access {
            token: fresh.access_token,
            expires_at: fresh.expires_at,
            scopes: fresh.scopes,
        });
        Ok(token)
    }
}

/// The query of every write: whether guests are e-mailed about the change (Google's
/// default is not to), and that the app understands video meetings.
fn send_updates(notify: bool) -> &'static [(&'static str, &'static str)] {
    // Always said along: without it Google ignores what a write says about the event's
    // video meeting (and would drop the meeting from an event that has one).
    if notify {
        &[("conferenceDataVersion", "1"), ("sendUpdates", "all")]
    } else {
        &[("conferenceDataVersion", "1")]
    }
}

/// For writes: a missing event or calendar is its own kind of error.
fn gone_if_missing(error: ApiError) -> ApiError {
    match error {
        ApiError::Status {
            status: 404 | 410, ..
        } => ApiError::Gone,
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use wiremock::matchers::{
        body_json, header, method, path, query_param, query_param_is_missing,
    };
    use wiremock::{Mock, MockServer, ResponseTemplate};

    async fn client(server: &MockServer) -> GoogleClient {
        Mock::given(method("POST"))
            .and(path("/token"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"access_token": "fresh", "expires_in": 3600})),
            )
            .mount(server)
            .await;
        GoogleClient::new(
            reqwest::Client::new(),
            ClientConfig {
                client_id: "id".into(),
                client_secret: None,
            },
            Endpoints {
                auth: format!("{}/auth", server.uri()),
                token: format!("{}/token", server.uri()),
                calendar_api: server.uri(),
                people_api: format!("{}/people-api", server.uri()),
            },
            "refresh".into(),
        )
    }

    #[tokio::test]
    async fn follows_pages_and_returns_the_final_sync_token() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/calendars/team@example.com/events"))
            .and(header("authorization", "Bearer fresh"))
            .and(query_param("singleEvents", "false"))
            .and(query_param_is_missing("pageToken"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "items": [{"id": "a"}], "nextPageToken": "p2"
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/calendars/team@example.com/events"))
            .and(query_param("pageToken", "p2"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "items": [{"id": "b"}], "nextSyncToken": "sync-1"
            })))
            .mount(&server)
            .await;

        let counts = std::cell::RefCell::new(Vec::new());
        let listing = client(&server)
            .await
            .list_events("team@example.com", None, &|so_far| {
                counts.borrow_mut().push(so_far)
            })
            .await
            .unwrap();
        // Told after each page how many events have arrived.
        assert_eq!(*counts.borrow(), [1, 2]);
        let ids: Vec<_> = listing
            .items
            .iter()
            .map(|e| e["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["a", "b"]);
        assert_eq!(listing.sync_token.as_deref(), Some("sync-1"));
    }

    #[tokio::test]
    async fn people_are_searched_in_contacts_other_contacts_and_the_directory() {
        let server = MockServer::start().await;
        let person = |name: &str, emails: &[&str]| {
            json!({
                "names": [{"displayName": name}],
                "emailAddresses": emails.iter().map(|e| json!({"value": e})).collect::<Vec<_>>()
            })
        };
        Mock::given(method("GET"))
            .and(path("/people-api/people:searchContacts"))
            .and(query_param("query", "an"))
            .and(query_param("readMask", "names,emailAddresses,photos"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "results": [{"person": person("Ann Lee", &["ann@x.org", "ann@home.example"])}]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/people-api/otherContacts:search"))
            .and(query_param("query", "an"))
            // Google refuses this search when pictures are asked for.
            .and(query_param("readMask", "names,emailAddresses"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "results": [
                    {"person": person("A. Lee", &["ANN@x.org"])},
                    {"person": {"emailAddresses": [{"value": "andy@y.org"}]}}
                ]
            })))
            .mount(&server)
            .await;
        // An ordinary account has no directory: that search is refused, and left out.
        Mock::given(method("GET"))
            .and(path("/people-api/people:searchDirectoryPeople"))
            .respond_with(ResponseTemplate::new(403))
            .mount(&server)
            .await;

        let all = [
            Permission::Contacts,
            Permission::OtherContacts,
            Permission::Directory,
        ];
        let found = client(&server)
            .await
            .search_people("an", &all)
            .await
            .unwrap();
        let listed: Vec<(&str, &str)> = found
            .iter()
            .map(|p| (p.name.as_str(), p.email.as_str()))
            .collect();
        assert_eq!(
            listed,
            [
                ("Ann Lee", "ann@x.org"),
                ("Ann Lee", "ann@home.example"),
                ("", "andy@y.org")
            ]
        );
    }

    #[test]
    fn a_picture_is_the_persons_own_and_the_primary_one_first() {
        let person = json!({"photos": [
            {"url": "https://lh3.googleusercontent.com/drawn-letter", "default": true,
             "metadata": {"primary": true}},
            {"url": "https://lh3.googleusercontent.com/other"},
            {"url": "https://lh3.googleusercontent.com/primary", "metadata": {"primary": true}}
        ]});
        assert_eq!(
            photo_in(&person).as_deref(),
            Some("https://lh3.googleusercontent.com/primary")
        );
        // Google's drawn letter only: no picture of their own.
        let lettered =
            json!({"photos": [{"url": "https://lh3.googleusercontent.com/a", "default": true}]});
        assert_eq!(photo_in(&lettered), None);
        assert_eq!(photo_in(&json!({})), None);
    }

    #[test]
    fn pictures_come_only_from_googles_picture_servers() {
        assert!(picture_address_allowed(
            "https://lh3.googleusercontent.com/a/ACg8oc=s100"
        ));
        assert!(picture_address_allowed(
            "https://lh6.googleusercontent.com/x"
        ));
        for refused in [
            "http://lh3.googleusercontent.com/a",
            "https://googleusercontent.com.example.org/a",
            "https://example.org/lh3.googleusercontent.com/a",
            "https://evilgoogleusercontent.com/a",
            // Other services under the same name are not picture servers.
            "https://script.googleusercontent.com/a",
            "https://lh.googleusercontent.com/a",
            "https://lh3x.googleusercontent.com/a",
            // Nor another port.
            "https://lh3.googleusercontent.com:8443/a",
            "file:///etc/passwd",
            "not an address",
        ] {
            assert!(!picture_address_allowed(refused), "{refused}");
        }
    }

    #[tokio::test]
    async fn a_picture_is_downloaded_at_the_size_asked_and_not_beyond_a_limit() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/small"))
            .and(query_param("sz", "96"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![7u8; 100]))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/huge"))
            .respond_with(
                ResponseTemplate::new(200).set_body_bytes(vec![0u8; MAX_PICTURE_BYTES + 1]),
            )
            .mount(&server)
            .await;
        let http = reqwest::Client::new();
        let small = fetch_picture(&http, &format!("{}/small", server.uri()), 96).await;
        assert_eq!(small.unwrap(), vec![7u8; 100]);
        let huge = fetch_picture(&http, &format!("{}/huge", server.uri()), 96).await;
        assert!(huge.is_err());
        // The public function refuses anything but Google's servers before asking.
        let refused = download_picture(&http, &format!("{}/small", server.uri()), 96).await;
        assert!(refused.is_err());
        let asked = server.received_requests().await.unwrap();
        assert_eq!(asked.len(), 2);
        // Pictures are public: the account's sign-in does not go with the request.
        assert!(
            asked
                .iter()
                .all(|r| !r.headers.contains_key("authorization"))
        );
    }

    #[tokio::test]
    async fn a_guests_picture_is_found_by_their_exact_address() {
        let server = MockServer::start().await;
        let found = |email: &str, photo: &str| {
            json!({"results": [{"person": {
                "names": [{"displayName": "Someone"}],
                "emailAddresses": [{"value": email}],
                "photos": [{"url": photo}]
            }}]})
        };
        // The contacts know only someone whose address starts the same way.
        Mock::given(method("GET"))
            .and(path("/people-api/people:searchContacts"))
            .and(query_param("query", "ann@x.org"))
            .respond_with(ResponseTemplate::new(200).set_body_json(found(
                "ann@x.org.example",
                "https://lh3.googleusercontent.com/wrong",
            )))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/people-api/people:searchDirectoryPeople"))
            .and(query_param("query", "ann@x.org"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"people": [{
                "emailAddresses": [{"value": "Ann@X.org"}],
                "photos": [{"url": "https://lh3.googleusercontent.com/ann"}]
            }]})))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .mount(&server)
            .await;

        let client = client(&server).await;
        let all = [
            Permission::Contacts,
            Permission::OtherContacts,
            Permission::Directory,
        ];
        let photo = client.find_photo("ann@x.org", &all).await.unwrap();
        assert_eq!(
            photo.as_deref(),
            Some("https://lh3.googleusercontent.com/ann")
        );
        // Without the directory there is none.
        let photo = client
            .find_photo("ann@x.org", &[Permission::Contacts])
            .await
            .unwrap();
        assert_eq!(photo, None);
    }

    #[tokio::test]
    async fn a_picture_is_not_fetched_from_where_a_redirect_points_outside_google() {
        let server = MockServer::start().await;
        // A picture server's answer sends the app on to another computer.
        Mock::given(method("GET"))
            .and(path("/first"))
            .respond_with(
                ResponseTemplate::new(302)
                    .insert_header("location", format!("{}/elsewhere", server.uri())),
            )
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/elsewhere"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![7u8; 10]))
            .mount(&server)
            .await;
        let secs = std::time::Duration::from_secs;
        let http = picture_http_client(secs(5), secs(5)).unwrap();
        let answer = fetch_picture(&http, &format!("{}/first", server.uri()), 96).await;
        assert!(answer.is_err());
        let asked = server.received_requests().await.unwrap();
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].url.path(), "/first");
    }

    #[tokio::test]
    async fn a_picture_lookup_google_could_not_answer_is_an_error_a_refused_one_is_not() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/people-api/people:searchContacts"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/people-api/people:searchDirectoryPeople"))
            .respond_with(ResponseTemplate::new(403))
            .mount(&server)
            .await;
        let client = client(&server).await;
        // Busy: to be tried again later.
        let busy = client
            .find_photo("ann@x.org", &[Permission::Contacts])
            .await;
        assert!(busy.is_err_and(|error| error.is_transient()));
        // Refused: there is no picture to be had.
        let refused = client
            .find_photo("ann@x.org", &[Permission::Directory])
            .await
            .unwrap();
        assert_eq!(refused, None);
    }

    #[tokio::test]
    async fn the_accounts_own_picture_is_read_from_its_profile() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/people-api/people/me"))
            .and(query_param("personFields", "photos"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "resourceName": "people/1",
                "photos": [{"url": "https://lh3.googleusercontent.com/me",
                            "metadata": {"primary": true}}]
            })))
            .mount(&server)
            .await;
        let photo = client(&server).await.own_photo().await.unwrap();
        assert_eq!(
            photo.as_deref(),
            Some("https://lh3.googleusercontent.com/me")
        );
    }

    #[tokio::test]
    async fn a_search_no_source_answers_is_an_error() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(403).set_body_string("insufficient scopes"))
            .mount(&server)
            .await;
        let client = client(&server).await;
        let result = client.search_people("an", &[Permission::Contacts]).await;
        assert!(matches!(result, Err(ApiError::Status { status: 403, .. })));
        // A source the account has not given is not asked at all.
        assert_eq!(client.search_people("an", &[]).await.unwrap(), vec![]);
        let asked = server.received_requests().await.unwrap();
        let searches = asked.iter().filter(|r| r.url.path().contains("people-api"));
        // The one allowed source twice: to get ready, and the search.
        assert_eq!(searches.count(), 2);
    }

    #[tokio::test]
    async fn a_calendar_is_added_to_the_list_and_taken_off_it() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/users/me/calendarList"))
            .and(body_json(json!({"id": "ann@example.com"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .expect(1)
            .mount(&server)
            .await;
        // An identifier with characters that mean something in an address.
        Mock::given(method("DELETE"))
            .and(path(
                "/users/me/calendarList/en.usa%23holiday@group.v.calendar.google.com",
            ))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/users/me/calendarList"))
            .and(body_json(json!({"id": "stranger@example.com"})))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;

        let client = client(&server).await;
        client.subscribe_calendar("ann@example.com").await.unwrap();
        client
            .unsubscribe_calendar("en.usa#holiday@group.v.calendar.google.com")
            .await
            .unwrap();
        // Not shared with the account, or not there at all.
        let refused = client.subscribe_calendar("stranger@example.com").await;
        assert!(matches!(refused, Err(ApiError::Gone)));
    }

    #[tokio::test]
    async fn the_first_search_tells_google_to_get_ready_first() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .mount(&server)
            .await;
        let client = client(&server).await;
        let all = [
            Permission::Contacts,
            Permission::OtherContacts,
            Permission::Directory,
        ];
        client.search_people("an", &all).await.unwrap();
        client.search_people("ann", &all).await.unwrap();

        let asked = server.received_requests().await.unwrap();
        let searches: Vec<String> = asked
            .iter()
            .filter(|r| r.url.path().contains("people-api"))
            .map(|r| {
                let query = r.url.query_pairs().find(|(k, _)| k == "query").unwrap().1;
                format!("{} {query}", r.url.path().rsplit('/').next().unwrap())
            })
            .collect();
        assert_eq!(
            searches,
            [
                // Getting ready: contacts and other contacts; the directory has none.
                "people:searchContacts ",
                "otherContacts:search ",
                "people:searchContacts an",
                "otherContacts:search an",
                "people:searchDirectoryPeople an",
                // Once is enough.
                "people:searchContacts ann",
                "otherContacts:search ann",
                "people:searchDirectoryPeople ann",
            ]
        );
    }

    #[tokio::test]
    async fn a_picture_lookup_first_does_not_keep_the_other_collections_from_getting_ready() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .mount(&server)
            .await;
        let client = client(&server).await;
        // An event is opened (a guest's picture is looked up in the contacts) before
        // the user types a guest's name.
        client
            .find_photo("bob@x.org", &[Permission::Contacts])
            .await
            .unwrap();
        let all = [Permission::Contacts, Permission::OtherContacts];
        client.search_people("an", &all).await.unwrap();

        let asked = server.received_requests().await.unwrap();
        let searches: Vec<String> = asked
            .iter()
            .filter(|r| r.url.path().contains("people-api"))
            .map(|r| {
                let query = r.url.query_pairs().find(|(k, _)| k == "query").unwrap().1;
                format!("{} {query}", r.url.path().rsplit('/').next().unwrap())
            })
            .collect();
        assert_eq!(
            searches,
            [
                "people:searchContacts ",
                "people:searchContacts bob@x.org",
                // The other contacts get ready before their first search.
                "otherContacts:search ",
                "people:searchContacts an",
                "otherContacts:search an",
            ]
        );
    }

    #[tokio::test]
    async fn a_person_found_twice_keeps_the_picture_of_either() {
        let server = MockServer::start().await;
        // Other contacts come first and have no pictures; the directory has one.
        Mock::given(method("GET"))
            .and(path("/people-api/otherContacts:search"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"results": [
                {"person": {"names": [{"displayName": "Ann"}],
                            "emailAddresses": [{"value": "ann@x.org"}]}}
            ]})))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/people-api/people:searchDirectoryPeople"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"people": [{
                "names": [{"displayName": "Ann Lee"}],
                "emailAddresses": [{"value": "Ann@X.org"}],
                "photos": [{"url": "https://lh3.googleusercontent.com/ann"}]
            }]})))
            .mount(&server)
            .await;
        let client = client(&server).await;
        let found = client
            .search_people("an", &[Permission::OtherContacts, Permission::Directory])
            .await
            .unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Ann");
        assert_eq!(
            found[0].photo.as_deref(),
            Some("https://lh3.googleusercontent.com/ann")
        );
    }

    #[test]
    fn a_picture_goes_only_with_the_records_own_address() {
        // A directory profile with the person's private address beside the work one. The
        // private one is first: the mark decides, not the place in the list.
        let answer = json!({"people": [{
            "names": [{"displayName": "Ann Lee"}],
            "emailAddresses": [
                {"value": "ann.lee@gmail.example", "metadata": {}},
                {"value": "ann@work.example", "metadata": {"primary": true}}
            ],
            "photos": [{"url": "https://lh3.googleusercontent.com/work"}]
        }, {
            // One address only: it is the record's own, marked or not.
            "emailAddresses": [{"value": "bob@x.org"}],
            "photos": [{"url": "https://lh3.googleusercontent.com/bob"}]
        }]});
        let found: Vec<(String, Option<String>)> = people_in(&answer)
            .into_iter()
            .map(|person| (person.email, person.photo))
            .collect();
        assert_eq!(
            found,
            [
                ("ann.lee@gmail.example".to_owned(), None),
                (
                    "ann@work.example".to_owned(),
                    Some("https://lh3.googleusercontent.com/work".to_owned())
                ),
                (
                    "bob@x.org".to_owned(),
                    Some("https://lh3.googleusercontent.com/bob".to_owned())
                ),
            ]
        );
    }

    #[test]
    fn a_renewal_of_the_sign_in_google_could_not_answer_is_transient() {
        let busy = ApiError::Auth(AuthError::Rejected {
            status: 503,
            body: String::new(),
        });
        assert!(busy.is_transient());
        let refused = ApiError::Auth(AuthError::Rejected {
            status: 400,
            body: String::new(),
        });
        assert!(!refused.is_transient());
        assert!(!ApiError::Auth(AuthError::Expired).is_transient());
    }

    #[tokio::test]
    async fn fetches_and_moves_an_event() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/calendars/me@example.com/events/e1"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"id": "e1", "etag": "\"1\""})),
            )
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/calendars/me@example.com/events/e1/move"))
            .and(query_param("destination", "trips@group"))
            .and(query_param("sendUpdates", "none"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"id": "e1", "etag": "\"2\""})),
            )
            .expect(1)
            .mount(&server)
            .await;
        let client = client(&server).await;
        let found = client.get_event("me@example.com", "e1").await.unwrap();
        assert_eq!(found["etag"], "\"1\"");
        let moved = client
            .move_event("me@example.com", "e1", "trips@group", false)
            .await
            .unwrap();
        assert_eq!(moved["etag"], "\"2\"");
    }

    #[tokio::test]
    async fn creates_renames_colours_and_deletes_a_calendar() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/calendars"))
            .and(body_json(
                json!({"summary": "Trips", "timeZone": "Europe/Prague"}),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "c1@group"})))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("PATCH"))
            .and(path("/calendars/c1@group"))
            .and(body_json(json!({"summary": "Travel"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("PATCH"))
            .and(path("/users/me/calendarList/c1@group"))
            .and(body_json(json!({"colorId": "8"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("PATCH"))
            .and(path("/users/me/calendarList/c1@group"))
            .and(body_json(json!({"summaryOverride": "Mine"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/calendars/c1@group"))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/calendars/gone@group"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;

        let client = client(&server).await;
        let id = client
            .create_calendar("Trips", "Europe/Prague")
            .await
            .unwrap();
        assert_eq!(id, "c1@group");
        client.rename_calendar(&id, "Travel").await.unwrap();
        client.set_calendar_color(&id, 8).await.unwrap();
        client.set_calendar_own_name(&id, "Mine").await.unwrap();
        client.delete_calendar(&id).await.unwrap();
        assert!(matches!(
            client.delete_calendar("gone@group").await,
            Err(ApiError::Gone)
        ));
    }

    #[test]
    fn google_settings_are_read_in_the_apps_terms() {
        let items = [
            json!({"id": "weekStart", "value": "0"}),
            json!({"id": "format24HourTime", "value": "false"}),
            json!({"id": "timezone", "value": "Europe/Prague"}),
        ];
        assert_eq!(
            UserSettings::from_items(&items),
            UserSettings {
                week_start: Some(6),
                twelve_hour: Some(true)
            }
        );
        let monday = [json!({"id": "weekStart", "value": "1"})];
        assert_eq!(UserSettings::from_items(&monday).week_start, Some(0));
        let saturday = [json!({"id": "weekStart", "value": "6"})];
        assert_eq!(UserSettings::from_items(&saturday).week_start, Some(5));
        let odd = [
            json!({"id": "weekStart", "value": "9"}),
            json!({"id": "format24HourTime"}),
        ];
        assert_eq!(UserSettings::from_items(&odd), UserSettings::default());
    }

    #[tokio::test]
    async fn fetches_the_accounts_settings() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/users/me/settings"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "items": [{"id": "weekStart", "value": "1"},
                          {"id": "format24HourTime", "value": "true"}]
            })))
            .expect(1)
            .mount(&server)
            .await;
        let settings = client(&server).await.user_settings().await.unwrap();
        assert_eq!(settings.week_start, Some(0));
        assert_eq!(settings.twelve_hour, Some(false));
    }

    #[tokio::test]
    async fn sends_the_sync_token_and_reports_410_as_invalid_token() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/users/me/calendarList"))
            .and(query_param("syncToken", "stale"))
            .respond_with(ResponseTemplate::new(410))
            .mount(&server)
            .await;

        let result = client(&server).await.list_calendars(Some("stale")).await;
        assert!(matches!(result, Err(ApiError::SyncTokenInvalid)));
    }

    #[tokio::test]
    async fn creates_changes_and_deletes_an_event() {
        let server = MockServer::start().await;
        let events = "/calendars/me@example.com/events";
        Mock::given(method("POST"))
            .and(path(events))
            .and(body_json(json!({"summary": "Lunch"})))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"id": "e1", "etag": "\"1\"", "summary": "Lunch"})),
            )
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("PATCH"))
            .and(path(format!("{events}/e1")))
            .and(header("if-match", "\"1\""))
            .and(body_json(json!({"summary": "Late lunch"})))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"id": "e1", "etag": "\"2\"", "summary": "Late lunch"})),
            )
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("DELETE"))
            .and(path(format!("{events}/e1")))
            .and(header("if-match", "\"2\""))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&server)
            .await;

        let client = client(&server).await;
        let created = client
            .insert_event("me@example.com", &json!({"summary": "Lunch"}), false)
            .await
            .unwrap();
        assert_eq!(created["id"], "e1");
        let changed = client
            .patch_event(
                "me@example.com",
                "e1",
                &json!({"summary": "Late lunch"}),
                created["etag"].as_str(),
                false,
            )
            .await
            .unwrap();
        assert_eq!(changed["summary"], "Late lunch");
        client
            .delete_event("me@example.com", "e1", changed["etag"].as_str(), false)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn guests_are_told_only_when_asked_and_occurrences_are_listed() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path("/calendars/c/events/quiet"))
            .and(query_param_is_missing("sendUpdates"))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/calendars/c/events/told"))
            .and(query_param("sendUpdates", "all"))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/calendars/c/events/series/instances"))
            .and(query_param("timeMin", "2026-11-17T10:00:00+00:00"))
            .and(query_param("timeMax", "2026-11-17T10:00:01+00:00"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"items": [{"id": "series_20261117T100000Z"}]})),
            )
            .expect(1)
            .mount(&server)
            .await;

        let client = client(&server).await;
        client
            .delete_event("c", "quiet", None, false)
            .await
            .unwrap();
        client.delete_event("c", "told", None, true).await.unwrap();
        let from = "2026-11-17T10:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let found = client
            .instances("c", "series", from, from + chrono::Duration::seconds(1))
            .await
            .unwrap();
        assert_eq!(found[0]["id"], "series_20261117T100000Z");
    }

    #[tokio::test]
    async fn a_write_reports_a_newer_version_and_a_missing_event() {
        let server = MockServer::start().await;
        Mock::given(method("PATCH"))
            .and(path("/calendars/c/events/stale"))
            .respond_with(ResponseTemplate::new(412))
            .mount(&server)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/calendars/c/events/deleted"))
            .respond_with(ResponseTemplate::new(410))
            .mount(&server)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/calendars/c/events/unknown"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;

        let client = client(&server).await;
        let patched = client
            .patch_event("c", "stale", &json!({"summary": "x"}), Some("\"1\""), false)
            .await;
        assert!(matches!(patched, Err(ApiError::Changed)));
        for id in ["deleted", "unknown"] {
            let deleted = client.delete_event("c", id, None, false).await;
            assert!(matches!(deleted, Err(ApiError::Gone)), "{id}");
        }
    }

    #[tokio::test]
    async fn refreshes_and_retries_once_after_401() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/calendars/primary"))
            .and(header("authorization", "Bearer revoked"))
            .respond_with(ResponseTemplate::new(401))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/calendars/primary"))
            .and(header("authorization", "Bearer fresh"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "me@example.com"})))
            .expect(1)
            .mount(&server)
            .await;

        let client = client(&server).await.with_access_token(
            "revoked".into(),
            Utc::now() + chrono::Duration::hours(1),
            None,
        );
        assert_eq!(client.account_email().await.unwrap(), "me@example.com");
    }
}
