// The closed set of page types (§2.6).
//
// Kept in its own module so `classify.mjs` and the tests can import the list
// without importing the whole rule cascade, and so a test can assert the two
// never drift apart.

/**
 * @typedef {string} PageType
 */

/** The closed set of page types the classifier may return. */
export const PAGE_TYPES = /** @type {readonly PageType[]} */ ([
  "SEARCH_RESULTS",
  "MEDIA_DETAIL",
  "MEDIA_LIBRARY",
  "LOGIN",
  "SIGNUP",
  "CHECKOUT",
  "ARTICLE",
  "VIDEO_PLAYER",
  "IMAGE_GALLERY",
  "MUSIC_LIBRARY",
  "DOCUMENT",
  "FORUM",
  "PROFILE",
  "PRODUCT",
  "HOME",
  "UNKNOWN",
]);

/**
 * @param {string} type
 * @returns {boolean}
 */
export function isPageType(type) {
  return /** @type {readonly string[]} */ (PAGE_TYPES).includes(String(type));
}
