import type { CapacitorConfig } from "@capacitor/cli";

const config: CapacitorConfig = {
  appId: "com.proteincounter.app",
  appName: "Protein",
  webDir: "dist",

  // The native shell has no origin of its own that also serves the API, so the
  // API base must be absolute on device. Same-origin "/api" still works in the
  // browser, where the Rust server serves the built assets.
  server: {
    androidScheme: "https",
    iosScheme: "https",
  },

  android: {
    // The built assets are served from disk, never from the network, so there is
    // nothing to allow-list for the shell itself.
    allowMixedContent: false,
  },

  ios: {
    contentInset: "always",
    backgroundColor: "#FAF6F0",
  },

  plugins: {
    // Reminders are delivered by the native scheduler where one exists.
    // The web build keeps using the service worker.
  },
};

export default config;