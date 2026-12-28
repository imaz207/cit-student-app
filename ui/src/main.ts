import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';

const target = document.getElementById('app');
if (!target) {
  throw new Error('root element #app not found');
}

const instance = mount(App, { target });

export default instance;
