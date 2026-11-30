// Removes everything this app stored on the device for one account.
//
// The account itself, the profile, and the sessions live on our servers, but
// the meals, recent foods, custom meals, and prices live in this browser's
// local storage. Deleting the account should not leave any of it behind.

const PREFIX = "protein.";

// Kept on purpose: the session is cleared by the caller, and the theme and
// the cookie choice are not personal data.
const KEEP = new Set(["protein.session", "protein.theme", "protein.consent"]);

export function clearLocalAccountData(userId: string): void {
  if (!userId) return;

  const keys: string[] = [];
  for (let i = 0; i < localStorage.length; i += 1) {
    const key = localStorage.key(i);
    if (key) keys.push(key);
  }

  for (const key of keys) {
    if (!key.startsWith(PREFIX) || KEEP.has(key)) continue;
    if (!key.includes(userId)) continue;
    localStorage.removeItem(key);
  }
}
