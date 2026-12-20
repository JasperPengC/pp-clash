"""Exercise the Windows caption of an isolated GPUI child, without moving the cursor."""
import ctypes as c
from ctypes import wintypes as wt
import json
import queue
import threading
import subprocess
import sys
import time

if sys.platform != 'win32':
    raise SystemExit(0)
user = c.WinDLL('user32', use_last_error=True)
user.SetProcessDpiAwarenessContext(c.c_void_p(-4))
user.SendMessageW.argtypes = [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM]
user.SendMessageW.restype = wt.LPARAM
user.GetDpiForWindow.argtypes = [wt.HWND]
user.GetClientRect.argtypes = [wt.HWND, c.POINTER(wt.RECT)]
user.ClientToScreen.argtypes = [wt.HWND, c.POINTER(wt.POINT)]
for name in ('IsZoomed', 'IsIconic'):
    getattr(user, name).argtypes = [wt.HWND]


def packed(x, y):
    return ((y & 65535) << 16) | (x & 65535)


def wait_for(check):
    deadline = time.monotonic() + 5
    while not check():
        if time.monotonic() >= deadline:
            raise AssertionError('Window did not reach expected state')
        time.sleep(0.08)
    time.sleep(0.25)


def exercise(app):
    hwnd = None

    @c.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    def visit(h, _):
        nonlocal hwnd
        pid = wt.DWORD()
        user.GetWindowThreadProcessId(c.c_void_p(h), c.byref(pid))
        if pid.value == app.pid and user.IsWindowVisible(c.c_void_p(h)):
            title = c.create_unicode_buffer(128)
            user.GetWindowTextW(c.c_void_p(h), title, len(title))
            if title.value == 'PP Clash':
                hwnd = h
        return True

    user.EnumWindows(visit, 0)
    assert hwnd

    def caption_at(offset):
        r = wt.RECT()
        user.GetClientRect(hwnd, c.byref(r))
        scale = user.GetDpiForWindow(hwnd) / 96
        x = round(offset * scale) + (r.right if offset < 0 else 0)
        y = round(30 * scale)
        pt = wt.POINT(x, y)
        user.ClientToScreen(hwnd, c.byref(pt))
        pos = packed(pt.x, pt.y)
        user.SendMessageW(hwnd, 0x200, 0, packed(x, y))  # WM_MOUSEMOVE
        time.sleep(0.12)
        actual = user.SendMessageW(hwnd, 0x84, 0, pos)  # WM_NCHITTEST
        return actual, pos

    def hit(offset, expected, click=False):
        # A DPI/size change is asynchronous. Recompute the screen point after
        # each frame until the new hit map is available, before sending a click.
        deadline = time.monotonic() + 4
        actual, pos = caption_at(offset)
        while actual != expected and time.monotonic() < deadline:
            actual, pos = caption_at(offset)
        print('caption hit test', offset, actual, flush=True)
        assert actual == expected, (offset, actual, expected)
        if click:
            for msg in (0xA1, 0xA2):  # WM_NCLBUTTONDOWN and WM_NCLBUTTONUP
                user.SendMessageW(hwnd, msg, actual, pos)

    events = queue.Queue()

    def read_commands():
        for line in app.stdout:
            if line.startswith('ppclash:'):
                events.put(json.loads(line[8:]))

    reader = threading.Thread(target=read_commands, daemon=True)
    reader.start()

    def send(**event):
        app.stdin.write(json.dumps(event) + '\n')
        app.stdin.flush()

    def click(x, y):
        rect = wt.RECT()
        user.GetClientRect(hwnd, c.byref(rect))
        scale = user.GetDpiForWindow(hwnd) / 96
        pos = packed((rect.right if x < 0 else 0) + round(x * scale), round(y * scale))
        for msg, button in ((0x200, 0), (0x201, 1), (0x202, 0)):
            user.SendMessageW(hwnd, msg, button, pos)
            time.sleep(0.06)

    state = dict(phase='running', session='example', profiles=[], groups=[], mode='rule',
                 mixedPort=7890, sysProxy=False, tun=False, busy=False, refreshing=[],
                 errors={}, counts={}, fixed={}, theme='light', textSize='standard', appVersion='0.0.0')
    send(event='state', data=state)
    send(event='focus', page='settings')
    rows = [dict(title='外观', detail='', key='theme'), dict(title='文字大小', detail='', key='size')]
    for key, x, y in [(None, 0, 0), ('size:larger', -131, 240), ('size:large', -75, 240),
                      ('size:standard', -187, 240), ('theme:dark', -75, 192), ('theme:light', -131, 192)]:
        if key:
            click(x, y)
        command = events.get(timeout=4)
        assert command['action'] == 'tool' and command['page'] == 'settings' and command.get('key') == key, command
        if key:
            state['theme' if key.startswith('theme') else 'textSize'] = key.split(':')[1]
            send(event='state', data=state)
        send(event='tool', page='settings', request=command['request'], rows=rows)
        time.sleep(0.35)
    print('Text size and theme controls passed', flush=True)
    click(80, 40)
    assert events.get(timeout=3) == {'action': 'open', 'page': 'update'}
    # Even a long failure message and a long title must leave the same right edge.
    state.update(textSize='large', activeId='0', errors={'1': '超时' * 1000},
                 profiles=[{'id': str(i), 'name': '测试订阅' * 30, 'sourceLabel': 'example.invalid', 'revision': 'mock-v1'} for i in range(120)])
    send(event='state', data=state)
    send(event='focus', page='profiles')
    time.sleep(0.45)
    for index in [1, 2]:
        for x, action in [(-142, 'refresh'), (-80, 'activate')]:
            click(x, 161 + index * 91)
            command = events.get(timeout=3)
            assert command == {'action': action, 'id': str(index)}, command
    print('Subscription actions passed', flush=True)
    click(-182, 252)
    time.sleep(0.5)
    if '--capture' in sys.argv:
        from shutil import copyfile
        copyfile('.cache/profiles.png', '.cache/editor-preview.png')
    click(-133, 341)  # 48h
    click(-68, 430)
    edit = events.get(timeout=4)
    assert edit['action'] == 'editProfile' and edit['id'] == '1' and edit['hours'] == 48, edit
    assert edit['revision'] == 'mock-v1' and edit.get('replacement') is None
    send(event='profileResult', request=edit['request'], error=None)
    time.sleep(0.4)
    click(-80, 252)
    assert events.get(timeout=3) == {'action': 'activate', 'id': '1'}
    print('Profile editor and save acknowledgement passed', flush=True)
    # Simulate a restored WebView generation while an editor is open.
    click(-182, 252)
    time.sleep(0.25)
    state.update(generation='restored', session='after-restore', textSize='larger')
    send(event='state', data=state)
    time.sleep(0.4)
    click(-142, 252)
    assert events.get(timeout=3) == {'action': 'refresh', 'id': '1'}
    print('Restore invalidates stale editor', flush=True)
    state['groups'] = [dict(name=name, type='Selector', manual=True, now=target, total=1,
                            nodes=[dict(name=target, type=kind, selected=True, delay=43)])
                       for name, target, kind in [('主策略', '子组', 'Selector'), ('子组', '节点 A', 'Trojan')]]
    send(event='state', data=state)
    send(event='focus', page='proxies')
    time.sleep(0.45)
    click(-243, 136)  # 策略详情
    time.sleep(0.35)
    click(-75, 401)  # 查看子组
    time.sleep(0.35)
    click(-56, 188)  # 固定子组中的具体节点
    assert events.get(timeout=3) == {'action': 'fixed', 'group': '子组', 'node': '节点 A'}
    print('Nested strategy navigation passed', flush=True)
    hit(35, 2)
    hit(335, 2)
    hit(-215, 1)
    hit(-325, 1)
    hit(-100, 8)
    hit(-65, 9, True)
    wait_for(lambda: user.IsZoomed(hwnd))
    hit(-65, 9, True)
    wait_for(lambda: not user.IsZoomed(hwnd))
    hit(-100, 8, True)
    wait_for(lambda: user.IsIconic(hwnd))
    user.ShowWindowAsync(c.c_void_p(hwnd), 9)
    wait_for(lambda: not user.IsIconic(hwnd))
    hit(-30, 20, True)
    assert app.wait(timeout=5) == 0
    reader.join(timeout=2)
    assert events.get(timeout=2)['action'] == 'close' and events.empty()


if __name__ == '__main__':
    binary = sys.argv[1] if len(sys.argv) == 2 and sys.argv[1] != '--capture' else 'crates/desktop-gpui/target/debug/ppclash-desktop.exe'
    with subprocess.Popen([binary, '--stdio', '--layout-test'] + (['--capture-editor'] if '--capture' in sys.argv else []), stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, text=True, encoding='utf-8') as child:
        try:
            assert '"action":"ready"' in child.stdout.readline()
            time.sleep(0.6)
            exercise(child)
            print('Window controls passed')
        finally:
            if child.poll() is None:
                child.kill()
