//! iOS hands the image to the system's share screen.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_foundation::{NSArray, NSData, NSString};
use objc2_ui_kit::{
    UIActivityTypeSaveToCameraRoll, UIActivityViewController, UIApplication, UIImage,
    UIViewController, UIWindowScene,
};

use super::ShareError;

#[allow(unsafe_code)]
pub(super) fn share(png: &[u8], _name: &str) -> Result<(), ShareError> {
    let main = MainThreadMarker::new().ok_or(ShareError::Failed)?;
    let image = UIImage::imageWithData(&NSData::with_bytes(png)).ok_or(ShareError::Failed)?;
    let front = front(main).ok_or(ShareError::Failed)?;
    let item: &AnyObject = &image;
    let items = NSArray::from_slice(&[item]);
    // SAFETY: an array of objects the share screen knows, and no activities of our own.
    let sheet = unsafe {
        UIActivityViewController::initWithActivityItems_applicationActivities(
            UIActivityViewController::alloc(main),
            &items,
            None,
        )
    };
    // Saving into Photos needs a permission the app does not ask for; Files and sharing do not.
    // SAFETY: a constant of UIKit.
    let photos: &NSString = unsafe { UIActivityTypeSaveToCameraRoll };
    sheet.setExcludedActivityTypes(Some(&NSArray::from_slice(&[photos])));
    // On an iPad the sheet is a popover and needs a place to point at.
    if let (Some(popover), Some(view)) = (sheet.popoverPresentationController(), front.view()) {
        popover.setSourceView(Some(&view));
        popover.setSourceRect(view.bounds());
    }
    front.presentViewController_animated_completion(&sheet, true, None);
    Ok(())
}

/// The view controller in front of the app's window.
fn front(main: MainThreadMarker) -> Option<Retained<UIViewController>> {
    let scenes = UIApplication::sharedApplication(main).connectedScenes();
    let window = scenes
        .iter()
        .filter_map(|scene| scene.downcast::<UIWindowScene>().ok())
        .find_map(|scene| scene.keyWindow())?;
    let mut front = window.rootViewController()?;
    while let Some(shown) = front.presentedViewController() {
        front = shown;
    }
    Some(front)
}
