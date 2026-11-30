"use client";

import { useEffect } from "react";

import { getToken, getUserProfile, setUser } from "@/lib/api";

/**
 * Mount once, render nothing: make the account shown in the UI match the
 * account the server actually has.
 *
 * Why this exists. Membership is server state (`users.wallet_address`), but the
 * UI reads it from a localStorage snapshot written at login time. That snapshot
 * never expires, so it drifts: a wallet unbound from another device, an account
 * deactivated elsewhere, a membership granted or revoked by hand — the page
 * keeps showing the old truth and the user has no way to tell. Showing "member"
 * while the server would refuse the request is the same class of bug as an
 * approval screen that says "no changes" over a diff that does exist.
 *
 * Rules:
 *  - Only talks to the server when a token exists; anonymous visitors cost zero
 *    extra requests.
 *  - A failed request is *not* proof of anything. If the token is still there
 *    (network blip, 5xx) the cached account is left alone; only when the auth
 *    layer has cleared the token (`authFetch` does that on a 401 it cannot
 *    refresh) do we tell the UI to drop the signed-in view.
 *  - Writes go through `setUser` + the existing `auth-change` event, so every
 *    listener (nav, membership context, panels) re-reads one source.
 */
export function AccountRefresh() {
  useEffect(() => {
    if (!getToken()) return;

    let cancelled = false;

    getUserProfile()
      .then((profile) => {
        if (cancelled) return;
        setUser(profile.user);
        window.dispatchEvent(new Event("auth-change"));
      })
      .catch(() => {
        if (cancelled) return;
        // Token gone ⇒ the session is dead; the cached account must go with it.
        if (!getToken()) {
          window.dispatchEvent(new Event("auth-change"));
        }
      });

    return () => {
      cancelled = true;
    };
  }, []);

  return null;
}
