# Privacy & Diagnostics

## Diagnostic Reports (Help > Send Diagnostic Report)

When you send a diagnostic report from within SineFlow, the report includes:

- SineFlow version and build info
- Operating system, CPU model, RAM size
- GPU model, vendor, driver
- Currently running framerate and frame budget
- List of loaded plugins and their versions
- The filename (not full path) of your currently active patch, if you opt to include it
- The last ~500 lines of the SineFlow log file
- The free-text description you write in the dialog
- A randomly-generated install ID (see below)

The report does NOT include:
- Your name, email, or any account information
- The full filesystem paths of your files
- The contents of any of your patches, presets, or media files
- Audio samples or video frames
- Network activity beyond what you explicitly send

## Install ID

On first launch, SineFlow generates a random UUID and stores it in `settings.json` next to
the application. This is the **install ID**.

The install ID lets us correlate multiple reports from the same machine without identifying
who you are. If you delete `settings.json`, a new install ID is generated next launch.

You may regenerate the install ID at any time from Settings.

## How Reports Are Sent

You choose how reports leave your computer:

- **Save to File**: writes the report to disk; you decide what to do with it.
- **Copy + Open Email**: copies the report JSON to your clipboard and opens your email client.
  You paste the report into the email and send it.
- **Copy + Open GitHub Issue**: copies the JSON and opens a pre-filled GitHub issue page.
  You paste the report into the issue body.

In all cases, **you are in control of what is sent and where**. SineFlow does not transmit
diagnostic reports automatically.

## Crash Reports

When SineFlow crashes, a crash report file is written to `crashes/` next to the application.
On the next launch, you are offered the option to send it. If you decline, the file remains
on your disk; you can delete it manually or send it later.

Crash reports are not transmitted unless you explicitly send them.
