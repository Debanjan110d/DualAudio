import { Check, Coffee, Download, ExternalLink, Shield } from "lucide-react";
import RoutingPreview from "./components/RoutingPreview.jsx";
import { SITE_CONFIG } from "./config/site.js";

const SAFETY_GUARANTEES = [
  "Never changes your Windows default playback, communications, or recording device",
  "Never installs virtual audio cable drivers or background Windows services",
  "Never writes audio routing keys to the Windows Registry or startup folder",
  "Runs strictly as a standard user with zero administrator elevation",
  "Stops audio capture and releases all WASAPI handles when you click Quit",
];

const PIPELINE_STEPS = [
  {
    step: "01",
    title: "Windows stays on your default device",
    body: "Keep playing movies, games, or browser audio through your normal Windows default output—Bluetooth headphones, speakers, or USB DAC.",
  },
  {
    step: "02",
    title: "Native Rust WASAPI loopback capture",
    body: "DualAudio taps the shared-mode mix directly from the Windows Core Audio engine without adding a virtual driver or routing audio back into the primary device.",
  },
  {
    step: "03",
    title: "Independent streams per headphone",
    body: "Each additional output gets its own lock-free ring buffer, channel mapping, sample-rate conversion, volume slider, mute toggle, and sync offset.",
  },
];

export default function App() {
  return (
    <div className="min-h-screen bg-[#f6f7f9] text-slate-900">
      <header className="border-b border-slate-200 bg-white">
        <div className="mx-auto flex max-w-6xl items-center justify-between gap-4 px-6 py-4">
          <a href="#top" className="flex items-center gap-2.5">
            <img
              src="/dualaudio-icon.png"
              alt="DualAudio icon"
              className="h-8 w-8 rounded-lg"
            />
            <span className="text-base font-semibold tracking-tight text-slate-950">
              DualAudio
            </span>
          </a>

          <nav aria-label="Product navigation" className="hidden items-center gap-6 text-sm text-slate-600 sm:flex">
            <a href="#how-it-works" className="hover:text-slate-950">
              How It Works
            </a>
            <a href="#safety" className="hover:text-slate-950">
              System Safety
            </a>
            <a href="#support" className="hover:text-slate-950">
              Buy Me a Chai
            </a>
          </nav>

          <div className="flex items-center gap-3">
            {SITE_CONFIG.githubRepoUrl && (
              <a
                href={SITE_CONFIG.githubRepoUrl}
                target="_blank"
                rel="noreferrer"
                className="text-sm font-medium text-slate-600 hover:text-slate-950"
              >
                GitHub
              </a>
            )}
            <a
              href="#download"
              className="rounded-lg border border-slate-300 bg-white px-3.5 py-1.5 text-sm font-medium text-slate-900 transition-colors hover:bg-slate-50"
            >
              Download
            </a>
          </div>
        </div>
      </header>

      <main id="top">
        <section className="mx-auto grid max-w-6xl items-center gap-10 px-6 py-14 lg:grid-cols-12 lg:py-20">
          <div className="space-y-6 lg:col-span-7">
            <p className="inline-block rounded-md border border-slate-300 bg-white px-2.5 py-1 font-mono text-xs font-medium tracking-wide text-slate-700">
              OPEN SOURCE · WINDOWS 10 &amp; 11
            </p>

            <h1 className="max-w-xl text-4xl font-semibold tracking-tight text-slate-950 sm:text-5xl">
              Listen through two headphones on Windows at once.
            </h1>

            <p className="max-w-xl text-base leading-relaxed text-slate-600 sm:text-lg">
              Two people, one laptop. Keep your Bluetooth headphones as the Windows default and duplicate the same system audio to wired or USB headphones—with separate volume controls and zero virtual audio cables.
            </p>

            <div id="download" className="flex flex-wrap items-center gap-4 pt-1">
              <a
                href={SITE_CONFIG.installerUrl}
                className="inline-flex items-center gap-2 rounded-lg bg-slate-950 px-5 py-3 text-sm font-semibold text-white transition-colors hover:bg-slate-800 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-slate-900"
              >
                <Download className="h-4 w-4" aria-hidden="true" />
                Download for Windows ({SITE_CONFIG.installerFileName})
              </a>

              <a
                href="#how-it-works"
                className="text-sm font-medium text-slate-700 underline underline-offset-4 hover:text-slate-950"
              >
                See how routing works
              </a>
            </div>

            <p className="font-mono text-xs text-slate-500">
              v{SITE_CONFIG.version} · {SITE_CONFIG.installerSizeLabel} per-user NSIS installer · Portable {SITE_CONFIG.portableFileName} also included · Desktop &amp; Start Menu shortcuts
            </p>
          </div>

          <div className="lg:col-span-5">
            <RoutingPreview />
          </div>
        </section>

        <section
          id="how-it-works"
          className="border-y border-slate-200 bg-white py-16"
        >
          <div className="mx-auto max-w-6xl px-6">
            <div className="max-w-2xl">
              <p className="font-mono text-xs font-semibold uppercase tracking-wider text-sky-700">
                Architecture
              </p>
              <h2 className="mt-2 text-2xl font-semibold tracking-tight text-slate-950 sm:text-3xl">
                Built natively on Windows Core Audio and Rust.
              </h2>
              <p className="mt-2 text-sm leading-relaxed text-slate-600">
                All audio capture, buffering, sample-rate conversion, and playback stay inside a lightweight Rust backend. Nothing passes through the UI thread.
              </p>
            </div>

            <div className="mt-10 grid gap-6 md:grid-cols-3">
              {PIPELINE_STEPS.map((item) => (
                <article
                  key={item.step}
                  className="rounded-xl border border-slate-200 bg-[#f6f7f9] p-6"
                >
                  <span className="font-mono text-xs font-semibold text-slate-500">
                    STEP {item.step}
                  </span>
                  <h3 className="mt-2 text-base font-semibold text-slate-950">
                    {item.title}
                  </h3>
                  <p className="mt-2 text-sm leading-relaxed text-slate-600">
                    {item.body}
                  </p>
                </article>
              ))}
            </div>
          </div>
        </section>

        <section id="safety" className="mx-auto max-w-6xl px-6 py-16">
          <div className="grid gap-10 lg:grid-cols-12">
            <div className="lg:col-span-7">
              <div className="flex items-center gap-2 text-sky-700">
                <Shield className="h-4 w-4" aria-hidden="true" />
                <span className="font-mono text-xs font-semibold uppercase tracking-wider">
                  Safe By Default
                </span>
              </div>
              <h2 className="mt-2 text-2xl font-semibold tracking-tight text-slate-950 sm:text-3xl">
                A temporary routing layer that leaves Windows untouched.
              </h2>
              <p className="mt-2 text-sm leading-relaxed text-slate-600">
                Virtual cable tools often hijack your default device and leave behind orphan drivers. DualAudio snapshots your Windows defaults before starting and verifies nothing changed when you stop.
              </p>

              <ul className="mt-6 space-y-3">
                {SAFETY_GUARANTEES.map((line) => (
                  <li key={line} className="flex items-start gap-2.5 text-sm text-slate-700">
                    <Check
                      className="mt-0.5 h-4 w-4 shrink-0 text-emerald-700"
                      aria-hidden="true"
                    />
                    <span>{line}</span>
                  </li>
                ))}
              </ul>
            </div>

            <aside className="rounded-xl border border-slate-200 bg-white p-6 lg:col-span-5">
              <h3 className="text-base font-semibold text-slate-950">
                Honest Hardware Notes
              </h3>
              <dl className="mt-4 space-y-4 text-sm">
                <div>
                  <dt className="font-medium text-slate-900">
                    Bluetooth A2DP Latency
                  </dt>
                  <dd className="mt-1 leading-relaxed text-slate-600">
                    Bluetooth headphones typically buffer 150–300 ms inside the wireless stack. User-space software cannot eliminate hardware codec delay, though DualAudio includes per-output Sync Offset controls (0–500 ms) for secondary devices.
                  </dd>
                </div>
                <div>
                  <dt className="font-medium text-slate-900">
                    System Tray Mode
                  </dt>
                  <dd className="mt-1 leading-relaxed text-slate-600">
                    Closing the window minimizes DualAudio to the Windows system tray while keeping audio playing. Clicking <strong>Quit DualAudio</strong> in the tray or window header stops all audio streams and exits cleanly.
                  </dd>
                </div>
              </dl>
            </aside>
          </div>
        </section>

        <section
          id="support"
          className="border-t border-slate-200 bg-white py-14"
        >
          <div className="mx-auto max-w-6xl px-6">
            <div className="flex flex-wrap items-center justify-between gap-6 rounded-2xl border border-amber-200 bg-amber-50/70 p-6 sm:p-8">
              <div className="max-w-xl">
                <div className="flex items-center gap-2 text-amber-900">
                  <Coffee className="h-4 w-4" aria-hidden="true" />
                  <span className="font-mono text-xs font-semibold uppercase tracking-wider">
                    Support Open Source
                  </span>
                </div>
                <h2 className="mt-2 text-2xl font-semibold tracking-tight text-slate-950">
                  Buy Me a Chai
                </h2>
                <p className="mt-2 text-sm leading-relaxed text-slate-700">
                  DualAudio is free, open-source Windows software with no paywalls, ads, or telemetry. If it made movie night or late-night co-listening easier, you can buy the developer a chai.
                </p>
              </div>

              <div>
                {SITE_CONFIG.buyMeAChaiUrl ? (
                  <a
                    href={SITE_CONFIG.buyMeAChaiUrl}
                    target="_blank"
                    rel="noreferrer"
                    className="inline-flex items-center gap-2 rounded-lg bg-amber-900 px-5 py-3 text-sm font-semibold text-white transition-colors hover:bg-amber-800"
                  >
                    <Coffee className="h-4 w-4" aria-hidden="true" />
                    Buy Me a Chai
                    <ExternalLink className="h-3.5 w-3.5" aria-hidden="true" />
                  </a>
                ) : (
                  <div className="rounded-lg border border-amber-300 bg-white px-4 py-3 text-xs text-slate-700">
                    <p className="font-medium text-slate-900">
                      Creator link ready to configure
                    </p>
                    <p className="mt-0.5 font-mono text-[11px] text-slate-500">
                      Set buyMeAChaiUrl in website/src/config/site.js
                    </p>
                  </div>
                )}
              </div>
            </div>
          </div>
        </section>
      </main>

      <footer className="border-t border-slate-200 bg-[#f6f7f9] py-8">
        <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4 px-6 text-xs text-slate-500">
          <span>DualAudio · Open-source MIT-licensed Windows multi-output audio utility</span>
          <div className="flex items-center gap-4">
            {SITE_CONFIG.githubRepoUrl && (
              <a
                href={SITE_CONFIG.githubRepoUrl}
                target="_blank"
                rel="noreferrer"
                className="underline underline-offset-2 hover:text-slate-800"
              >
                Source on GitHub
              </a>
            )}
            <span>v{SITE_CONFIG.version} · No virtual drivers · No background services after Quit</span>
          </div>
        </div>
      </footer>
    </div>
  );
}
