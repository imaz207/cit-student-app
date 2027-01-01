import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';

type GateWindow = Window & { __CIT_WEBVIEW_BLOCKED__?: boolean };

let instance: ReturnType<typeof mount> | undefined;

// The compatibility gate (public/webview-gate.js) renders an Arabic blocking
// screen on unsupported WebViews; do not mount the app over it.
if (!(window as GateWindow).__CIT_WEBVIEW_BLOCKED__) {
  const target = document.getElementById('app');
  if (!target) {
    throw new Error('root element #app not found');
  }

  instance = mount(App, { target });
}

export default instance;
