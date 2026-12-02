// Copyright © 2026 Wayne Davies. Free software under the GNU General Public License, version 3 or later.
// See LICENSE for the full text.
// SPDX-License-Identifier: GPL-3.0-or-later

// The Teams and Outlook extensions each carry a copy of sign-in-reader.js (an unpacked extension can
// only load files from its own folder); this keeps the two the same. Vitest runs it with `make check`.

import { readFileSync } from "node:fs";
import { beforeAll, describe, expect, it } from "vitest";

describe("sign-in-reader.js", () => {
  it("is the same in both extensions", () => {
    const teams = readFileSync("extensions/teams-capture/sign-in-reader.js", "utf8");
    const outlook = readFileSync("extensions/outlook-capture/sign-in-reader.js", "utf8");
    expect(outlook).toBe(teams);
  });
});

describe("forgetting a refused token", () => {
  /** A stand-in for the page's localStorage, with `entries`. */
  const storage = (entries) => {
    const m = new Map(Object.entries(entries));
    return {
      get length() {
        return m.size;
      },
      key: (i) => [...m.keys()][i] ?? null,
      getItem: (k) => (m.has(k) ? m.get(k) : null),
      removeItem: (k) => m.delete(k),
      keys: () => [...m.keys()].sort(),
    };
  };
  let forget;
  beforeAll(async () => {
    await import("./sign-in-reader.js");
    forget = globalThis.brainsteadForgetTokens;
  });

  it("drops only the page's cached mail access tokens, encrypted or not, and keeps the sign-in", () => {
    const client = "9199bf20-a13f-4107-85dc-02114787ef48";
    const ls = storage({
      // Newer MSAL, encrypted: the scopes are in the key.
      [`msal.2|acct|login.microsoftonline.com|accesstoken|${client}|tenant|https://outlook.office.com/analytics.readwrite https://outlook.office.com/mail.readwrite|`]:
        JSON.stringify({ id: "k", nonce: "n", data: "d" }),
      // Older MSAL, plain: the target says.
      [`acct-login.microsoftonline.com-accesstoken-${client}-tenant-x`]: JSON.stringify({
        credentialType: "AccessToken",
        target: "https://outlook.office.com/Mail.Read https://outlook.office.com/User.Read",
      }),
      // Another service's token, the refresh token and the account stay.
      [`msal.2|acct|login.microsoftonline.com|accesstoken|${client}|tenant|https://outlook.office.com/analytics.readwrite|`]: "{}",
      [`msal.2|acct|login.microsoftonline.com|refreshtoken|${client}|tenant|https://outlook.office.com/mail.readwrite|`]: "{}",
      "msal.2|acct|login.microsoftonline.com|account": "{}",
    });
    const was = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
    Object.defineProperty(globalThis, "localStorage", { value: ls, configurable: true, writable: true });
    expect(forget(["mail"])).toBe(2);
    expect(ls.keys()).toEqual([
      `msal.2|acct|login.microsoftonline.com|accesstoken|${client}|tenant|https://outlook.office.com/analytics.readwrite|`,
      "msal.2|acct|login.microsoftonline.com|account",
      `msal.2|acct|login.microsoftonline.com|refreshtoken|${client}|tenant|https://outlook.office.com/mail.readwrite|`,
    ]);
    // A service it doesn't know drops nothing.
    expect(forget(["chats"])).toBe(0);
    expect(forget([])).toBe(0);
    if (was) Object.defineProperty(globalThis, "localStorage", was);
    else delete globalThis.localStorage;
  });
});
