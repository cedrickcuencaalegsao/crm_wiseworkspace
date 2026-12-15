//! Browser cache for dashboard GraphQL payloads.
//! Database `wise`, object store `dashboards`, key = query name, value = JSON text.

use std::cell::Cell;

use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{IdbDatabase, IdbRequest, IdbTransactionMode};

const DB_NAME: &str = "wise";
const STORE: &str = "dashboards";

thread_local! {
    static CLOSED: Cell<bool> = const { Cell::new(false) };
}

fn is_closed() -> bool {
    CLOSED.with(Cell::get)
}

/// Refuse new dashboard reads and writes until the next sign-in.
pub fn block() {
    CLOSED.with(|closed| closed.set(true));
}

/// Allow dashboard caching again after a successful sign-in or refresh.
pub fn allow() {
    CLOSED.with(|closed| closed.set(false));
}

pub async fn get(id: &str) -> Option<String> {
    if is_closed() {
        return None;
    }
    let db = open().await.ok()?;
    if is_closed() {
        db.close();
        return None;
    }
    let value = read_value(&db, id).await;
    db.close();
    value
}

pub async fn put(id: &str, body: &str) -> Result<(), ()> {
    if is_closed() {
        return Err(());
    }
    let db = open().await.map_err(|_| ())?;
    if is_closed() {
        db.close();
        return Err(());
    }
    let result = write_value(&db, id, body).await;
    db.close();
    result
}

/// Delete the dashboard database. Further opens stay blocked until [`allow`].
pub async fn clear() {
    block();
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(Some(factory)) = window.indexed_db() else {
        return;
    };
    let Ok(request) = factory.delete_database(DB_NAME) else {
        return;
    };
    let _ = wait(request.as_ref()).await;
}

async fn read_value(db: &IdbDatabase, id: &str) -> Option<String> {
    let tx = db
        .transaction_with_str_and_mode(STORE, IdbTransactionMode::Readonly)
        .ok()?;
    let store = tx.object_store(STORE).ok()?;
    let request = store.get(&JsValue::from_str(id)).ok()?;
    let value = wait(&request).await.ok()?;
    value.as_string()
}

async fn write_value(db: &IdbDatabase, id: &str, body: &str) -> Result<(), ()> {
    let tx = db
        .transaction_with_str_and_mode(STORE, IdbTransactionMode::Readwrite)
        .map_err(|_| ())?;
    let store = tx.object_store(STORE).map_err(|_| ())?;
    let request = store
        .put_with_key(&JsValue::from_str(body), &JsValue::from_str(id))
        .map_err(|_| ())?;
    wait(&request).await.map_err(|_| ())?;
    Ok(())
}

async fn open() -> Result<IdbDatabase, JsValue> {
    if is_closed() {
        return Err(JsValue::NULL);
    }
    let window = web_sys::window().ok_or(JsValue::NULL)?;
    let factory = window.indexed_db()?.ok_or(JsValue::NULL)?;
    let request = factory.open_with_u32(DB_NAME, 1)?;
    let on_upgrade = Closure::once(move |event: web_sys::Event| {
        let Some(target) = event.target() else {
            return;
        };
        let Ok(request) = target.dyn_into::<web_sys::IdbOpenDbRequest>() else {
            return;
        };
        let Ok(result) = request.result() else {
            return;
        };
        let Ok(db) = result.dyn_into::<IdbDatabase>() else {
            return;
        };
        if !store_exists(&db) {
            let _ = db.create_object_store(STORE);
        }
    });
    request.set_onupgradeneeded(Some(on_upgrade.as_ref().unchecked_ref()));
    on_upgrade.forget();
    let value = wait(request.as_ref()).await?;
    let db = value.dyn_into::<IdbDatabase>()?;
    if is_closed() {
        db.close();
        return Err(JsValue::NULL);
    }
    close_on_version_change(&db);
    Ok(db)
}

fn close_on_version_change(db: &IdbDatabase) {
    let on_change = Closure::once(move |event: web_sys::Event| {
        let Some(target) = event.target() else {
            return;
        };
        if let Ok(db) = target.dyn_into::<IdbDatabase>() {
            db.close();
        }
    });
    db.set_onversionchange(Some(on_change.as_ref().unchecked_ref()));
    on_change.forget();
}

fn store_exists(db: &IdbDatabase) -> bool {
    let names = db.object_store_names();
    (0..names.length()).any(|index| names.item(index).as_deref() == Some(STORE))
}

async fn wait(request: &IdbRequest) -> Result<JsValue, JsValue> {
    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        let on_success = Closure::once(move || {
            let _ = resolve.call0(&JsValue::UNDEFINED);
        });
        let on_error = Closure::once(move || {
            let _ = reject.call0(&JsValue::UNDEFINED);
        });
        request.set_onsuccess(Some(on_success.as_ref().unchecked_ref()));
        request.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        on_success.forget();
        on_error.forget();
    });
    JsFuture::from(promise).await?;
    request.result()
}
