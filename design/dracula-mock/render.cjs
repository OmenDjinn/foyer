// Headless renderer (offscreen, never shown): ./render.sh -> renders/<screen>.png at 2560x1440.
const { app, BrowserWindow } = require('electron');
const fs = require('fs'), path = require('path');
const here = __dirname;
const screens = ['home', 'library', 'game', 'menu', 'quick', 'game-long', 'game-pill', 'menu-long', 'quick-long'];
app.disableHardwareAcceleration();
app.whenReady().then(async () => {
  const win = new BrowserWindow({ show: false, enableLargerThanScreen: true, width: 2560, height: 1440, useContentSize: true,
    webPreferences: { offscreen: true, backgroundThrottling: false } });
  win.setContentSize(2560, 1440); win.webContents.setFrameRate(5);
  let last = null;
  win.webContents.on('paint', (e, dirty, image) => { last = image; });
  for (const s of screens) {
    last = null;
    await win.loadFile(path.join(here, s + '.html'));
    await new Promise(r => setTimeout(r, 1500));
    win.webContents.invalidate();
    await new Promise(r => setTimeout(r, 1000));
    console.log(win.getContentSize(), await win.webContents.executeJavaScript('[innerWidth,innerHeight,devicePixelRatio]')); const sz = last.getSize();
    fs.writeFileSync(path.join(here, 'renders', s + '.png'), last.toPNG());
    console.log(s, sz.width + 'x' + sz.height);
  }
  app.quit();
});
