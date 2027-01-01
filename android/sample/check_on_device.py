"""Checks an APK of the sample on the connected device or emulator.

    python check_on_device.py sample-release.apk

It opens the screens, and checks that the reader shows the text and keeps the
place when the device rotates and when the system ends the process. It needs
`adb` in `PATH`. `ANDROID_SERIAL` chooses one of several devices. The settings
for the rotation of the device get their values back.
"""

import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ElementTree

PACKAGE = "me.yu7400ki.koton.sample"
ACTIVITY = f"{PACKAGE}/.MainActivity"
FIRST_WORDS = "「灯台の明かりが、"
TIMEOUT = 60


def adb(*arguments: str) -> str:
    result = subprocess.run(["adb", *arguments], capture_output=True, encoding="utf-8")
    if result.returncode != 0:
        sys.exit(f"adb {' '.join(arguments)} failed: {result.stdout}{result.stderr}")
    return result.stdout.strip()


def shell(command: str) -> str:
    return adb("shell", command)


def nodes() -> list[tuple[str, tuple[int, int, int, int]]]:
    """Returns the texts on the screen with their left, top, right, and bottom."""
    dump = subprocess.run(["adb", "exec-out", "uiautomator dump /dev/tty"], capture_output=True)
    text = dump.stdout.decode("utf-8", "replace")
    end = text.rfind("</hierarchy>")
    if end < 0:
        return []
    found = []
    for node in ElementTree.fromstring(text[text.index("<?xml") : end] + "</hierarchy>").iter("node"):
        if node.get("package") == PACKAGE:
            left, top, right, bottom = map(int, re.findall(r"-?\d+", node.get("bounds")))
            found.append((node.get("text"), (left, top, right, bottom)))
    return found


def wait_for(description: str, find):
    """Returns the first value of `find` on the nodes that counts as true."""
    deadline = time.monotonic() + TIMEOUT
    while True:
        shown = nodes()
        if value := find(shown):
            return value
        if time.monotonic() > deadline:
            sys.exit(f"Not on the screen: {description}. There is {[text for text, _ in shown if text]}")


def press(label: str) -> None:
    def center(shown):
        for text, (left, top, right, bottom) in shown:
            if text == label:
                return f"{(left + right) // 2} {(top + bottom) // 2}"

    shell(f"input tap {wait_for(label, center)}")


def size() -> tuple[int, int]:
    return wait_for("the app", lambda shown: shown and max((right, bottom) for _, (_, _, right, bottom) in shown))


def tap(x: float, y: float) -> None:
    """Taps a place that is given in relation to the size of the app."""
    width, height = size()
    shell(f"input tap {int(width * x)} {int(height * y)}")


def fling() -> None:
    """Scrolls the text forward with a quick swipe."""
    width, height = size()
    shell(f"input swipe {width // 2} {int(height * 0.7)} {width // 2} {int(height * 0.4)} 80")


def texts(shown) -> list[str]:
    """Returns the texts of `shown` without the time, which changes by itself."""
    return [text for text, _ in shown if text and not re.fullmatch(r"\d+:\d\d", text)]


def page() -> list[str]:
    """Returns the texts on the screen after they stopped changing."""
    before = None
    deadline = time.monotonic() + TIMEOUT
    while time.monotonic() < deadline:
        now = texts(nodes())
        if now and now == before:
            return now
        before = now
        time.sleep(0.5)
    sys.exit("The text does not come to rest.")


def expect(condition: bool, message: str) -> None:
    if not condition:
        sys.exit(message)


def rotate(rotation: int) -> None:
    before = size()
    # When `uiautomator` ends, it returns to the rotation at its start. The device has the new one when this returns.
    shell(f"wm user-rotation lock {rotation}")
    wait_for("the rotated app", lambda shown: shown and size() != before)


def restart() -> None:
    """Lets the system end the process of the app in the background, and returns to it."""
    process = shell(f"pidof {PACKAGE}")
    shell("input keyevent HOME")
    deadline = time.monotonic() + TIMEOUT
    # The system refuses while it still counts the app as visible.
    while shell(f"pidof {PACKAGE} || true") == process:
        expect(time.monotonic() < deadline, "The process does not end.")
        time.sleep(1)
        shell(f"am kill {PACKAGE}")
    start()
    expect(shell(f"pidof {PACKAGE}") != process, "The process is the same.")


def start() -> None:
    shell(f"am start -W -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n {ACTIVITY}")


def check_reader(mode: str, place: str) -> None:
    """Checks that `place`, the words at the position of the reader, stay on the screen."""
    before = page()
    expect(place in "".join(before), f"{mode}: {place} is not on the page: {before}")
    rotate(1)
    expect(place in "".join(page()), f"{mode}: the rotation lost {place}: {page()}")
    rotate(0)
    expect(page() == before, f"{mode}: the page is another after two rotations: {page()} instead of {before}")
    restart()
    expect(page() == before, f"{mode}: the page is another in a new process: {page()} instead of {before}")
    print(f"{mode}: the reader stays at {place}")


def check() -> None:
    start()
    press("小説を読む")
    wait_for("the text", lambda shown: any(text.startswith(FIRST_WORDS) for text, _ in shown))
    tap(0.5, 0.5)
    wait_for("the page without controls", lambda shown: all(text != "閉じる" for text, _ in shown))
    for _ in range(3):
        before = page()
        tap(0.1, 0.5)
        wait_for("the next page", lambda shown: texts(shown) not in ([], before))
        page()
    place = page()[0].strip()[:8]
    check_reader("vertical pages", place)

    for label, mode in ("横書き", "horizontal pages"), ("スクロール", "scrolled text"):
        tap(0.5, 0.5)
        press("文字と表示")
        press(label)
        press("文字と表示")
        wait_for("the text without the settings", lambda shown: all(text != label for text, _ in shown))
        tap(0.5, 0.5)
        wait_for("the text without controls", lambda shown: all(text != "閉じる" for text, _ in shown))
        if mode == "scrolled text":
            # The line that is read is still where the lower edge of the bar was. A fling aligns it with the screen.
            before = page()
            fling()
            wait_for("the text after the fling", lambda shown: texts(shown) not in ([], before))
            place = page()[0].strip()[:8]
        check_reader(mode, place)

    for label, text in (
        ("漫画を読む", "1 / 12"),
        ("NovelScreen を開く", "　朝の窓辺で"),
        ("ChapterScreen を開く", "　朝の窓辺で"),
        ("PageView を開く", ""),
    ):
        shell("input keyevent BACK")
        press(label)
        wait_for(text or label, lambda shown: shown and all(t != label for t, _ in shown))
        wait_for(text, lambda shown: any(t.startswith(text) for t, _ in shown))
        print(f"{label}: shown")


def main() -> None:
    adb("install", "-r", sys.argv[1])
    names = ("accelerometer_rotation", "user_rotation")
    settings = {name: shell(f"settings get system {name}") for name in names}
    try:
        shell("wm user-rotation lock 0")
        check()
    finally:
        for name, value in settings.items():
            shell(f"settings {'delete' if value == 'null' else 'put'} system {name} {'' if value == 'null' else value}")


main()
