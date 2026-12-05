import { mount } from "svelte";
import "./app.css";
import Main from "./views/Main.svelte";
import Wheel from "./views/Wheel.svelte";
import Island from "./views/Island.svelte";

const view = new URLSearchParams(location.search).get("view");
document.documentElement.dataset.view = view ?? "main";
const component = view === "wheel" ? Wheel : view === "island" ? Island : Main;

export default mount(component, { target: document.getElementById("app")! });
