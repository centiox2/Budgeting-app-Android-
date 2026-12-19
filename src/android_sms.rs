//! Android-only: asks for READ_SMS and reads Safaricom messages from the
//! inbox through the ContentResolver (via JNI), newest first.

use crate::sms::{self, Outcome};
use jni::objects::{JObject, JString, JValue};
use jni::JNIEnv;
use slint::android::AndroidApp;

const PERMISSION: &str = "android.permission.READ_SMS";
/// Enough history to find both balances even after many airtime/bundle texts.
const MAX_MESSAGES: i32 = 400;

/// Blocking; call from a worker thread. Shows the permission prompt if `ask`
/// is true and access hasn't been granted.
pub fn read(app: &AndroidApp, ask: bool) -> Outcome {
    match read_inner(app, ask) {
        Ok(o) => o,
        Err(e) => Outcome::Failed(e.to_string()),
    }
}

fn read_inner(app: &AndroidApp, ask: bool) -> jni::errors::Result<Outcome> {
    // SAFETY: android-activity hands out valid, process-lifetime pointers to
    // the JavaVM and to a global reference of the Activity.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr() as *mut jni::sys::JavaVM)? };
    let mut env = vm.attach_current_thread()?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr() as jni::sys::jobject) };

    let result = (|| {
        if !granted(&mut env, &activity)? {
            if ask {
                request(&mut env, &activity)?;
            }
            return Ok(Outcome::NoPermission { asked: ask });
        }
        let messages = query(&mut env, &activity)?;
        Ok(Outcome::Read(sms::read_inbox(messages.iter().map(|(b, t)| (b.as_str(), *t)))))
    })();
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    result
}

fn granted(env: &mut JNIEnv, activity: &JObject) -> jni::errors::Result<bool> {
    let name = env.new_string(PERMISSION)?;
    let r = env
        .call_method(activity, "checkSelfPermission", "(Ljava/lang/String;)I", &[JValue::Object(&name)])?
        .i()?;
    Ok(r == 0) // PackageManager.PERMISSION_GRANTED
}

fn request(env: &mut JNIEnv, activity: &JObject) -> jni::errors::Result<()> {
    let name = env.new_string(PERMISSION)?;
    let array = env.new_object_array(1, "java/lang/String", &name)?;
    env.call_method(activity, "requestPermissions", "([Ljava/lang/String;I)V", &[JValue::Object(&array), JValue::Int(7)])?;
    Ok(())
}

fn query(env: &mut JNIEnv, activity: &JObject) -> jni::errors::Result<Vec<(String, i64)>> {
    let resolver = env
        .call_method(activity, "getContentResolver", "()Landroid/content/ContentResolver;", &[])?
        .l()?;
    let uri_str = env.new_string("content://sms/inbox")?;
    let uri = env
        .call_static_method("android/net/Uri", "parse", "(Ljava/lang/String;)Landroid/net/Uri;", &[JValue::Object(&uri_str)])?
        .l()?;

    let body_col = env.new_string("body")?;
    let date_col = env.new_string("date")?;
    let projection = env.new_object_array(2, "java/lang/String", JObject::null())?;
    env.set_object_array_element(&projection, 0, &body_col)?;
    env.set_object_array_element(&projection, 1, &date_col)?;

    // Safaricom sends these as "MPESA" (sometimes "M-PESA" or "M-Shwari").
    let selection = env.new_string("address LIKE '%MPESA%' OR address LIKE '%M-PESA%' OR address LIKE '%SHWARI%'")?;
    let order = env.new_string("date DESC")?;
    let cursor = env
        .call_method(
            &resolver,
            "query",
            "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;",
            &[
                JValue::Object(&uri),
                JValue::Object(&projection),
                JValue::Object(&selection),
                JValue::Object(&JObject::null()),
                JValue::Object(&order),
            ],
        )?
        .l()?;
    if cursor.is_null() {
        return Ok(Vec::new());
    }

    let mut out = Vec::new();
    let mut n = 0;
    while n < MAX_MESSAGES && env.call_method(&cursor, "moveToNext", "()Z", &[])?.z()? {
        n += 1;
        let body = env.call_method(&cursor, "getString", "(I)Ljava/lang/String;", &[JValue::Int(0)])?.l()?;
        let date_ms = env.call_method(&cursor, "getLong", "(I)J", &[JValue::Int(1)])?.j()?;
        if !body.is_null() {
            let body = JString::from(body);
            let s: String = env.get_string(&body)?.into();
            out.push((s, date_ms / 1000));
            // Keep the local reference table small (older Androids cap it at 512).
            env.delete_local_ref(body)?;
        }
    }
    env.call_method(&cursor, "close", "()V", &[])?;
    Ok(out)
}
