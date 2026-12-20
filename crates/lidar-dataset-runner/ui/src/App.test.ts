import { flushPromises, mount } from "@vue/test-utils";
import { expect,it,vi } from "vitest";
import App from "./App.vue";
const invoke = vi.hoisted(()=>vi.fn(async (cmd:string,_args?:unknown)=>{
 if(cmd==="default_output_dir")return "/out";
 if(cmd==="terrain_catalog")return ["/presets",[["open-field","Поле"]]];
 if(cmd==="generate_dataset")throw new Error("Диск заполнен");
}));
vi.mock("@tauri-apps/api/core",()=>({invoke}));
vi.mock("@tauri-apps/api/path",()=>({join:async()=>"/out/run"}));
vi.mock("@tauri-apps/api/event",()=>({listen:async()=>()=>{}}));
vi.mock("@tauri-apps/plugin-dialog",()=>({open:async()=>null}));
it("sends weighted scans, converts percentages, surfaces failures",async()=>{
 const app=mount(App);
 await flushPromises();
 expect(app.text()).toContain("Поле");
 expect(app.find("canvas").exists()).toBe(false);
 await app.find("form").trigger("submit");
 await flushPromises();
 expect(invoke).toHaveBeenCalledWith("generate_dataset",expect.objectContaining({
  plan:expect.objectContaining({validation:0.2,noise:0.004,weights:{"open-field":1},shots:["single","bezier"]})
 }));
 expect(app.get('[role="alert"]').text()).toContain("Диск заполнен");
 app.unmount();
});
