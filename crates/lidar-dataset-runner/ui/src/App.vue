<script setup lang="ts">
import {computed,onMounted,onUnmounted,reactive,ref} from "vue";
import {invoke} from "@tauri-apps/api/core";
import {listen} from "@tauri-apps/api/event";
import {open} from "@tauri-apps/plugin-dialog";
import {join} from "@tauri-apps/api/path";
import {splitEstimates} from "./lib/recipe";

type Counts = Record<string,number>;
type Stats = {scans:number;points:number;bytes:number;elapsed_ms:number;terrains:number;cancelled:boolean;presets:Counts;classes:Counts;objects:Counts;splits:Counts};
const kinds:Record<string,string>={single:"Один ракурс",sphere:"Сфера 360°",line:"Прямая",orbit:"Орбита",polyline:"Ломаная",bezier:"Безье",stations:"Сферы с воздуха",ground:"Штативы 1,7 м"};
const labels:Record<string,string>={2:"Грунт",5:"Растительность",6:"Здания",7:"Шум",9:"Вода",1:"Прочее",buildings:"Здания",trees:"Деревья",bushes:"Кусты",grass:"Пучки травы",train:"Обучение",validation:"Проверка"};
const form=reactive({seed:42,terrains:5,validation:20,frames:5,rays:true,density:4,step:0.25,auto_fov:true,hfov:90,vfov:70,noise:0.4,extent:1.2,transmission:28,budget:250000,voxel:0.1});
const auto=ref(true),weights=ref<Counts>({}),amount=reactive<Counts>({single:1,bezier:1});
const entries=ref<[string,string][]>([]),root=ref(""),output=ref(""),query=ref(""),error=ref(""),folder=ref(""),running=ref(false);
const stats=ref<Stats>(),ready=ref(false), goal=ref(0);
const shots=computed(()=>Object.keys(kinds).flatMap(k=>Array(Math.min(100,Math.max(0,Math.floor(amount[k]||0)))).fill(k) as string[]));
const sum=computed(()=>Object.values(weights.value).reduce((n,v)=>n+Number(v),0));
const split=computed(()=>splitEstimates({terrainCount:form.terrains,scansPerTerrain:shots.value.length,validationShare:form.validation/100}));
const total=computed(()=>split.value.train+split.value.validation);
const fmt=(n:number)=>n.toLocaleString("ru-RU");
const display=(key:string)=>entries.value.find(([id])=>id===key)?.[1]??labels[key]??key;
const visible=computed(()=>entries.value.filter(pair=>pair.join(" ").toLowerCase().includes(query.value.trim().toLowerCase())));
const groups=computed<[string,Counts][]>(()=>stats.value?[["Пресеты",stats.value.presets],["Объекты",stats.value.objects],["Классы точек",stats.value.classes],["Территории",stats.value.splits]]:[]);
const status=computed(()=>running.value?"Генерация":error.value?"Ошибка":stats.value?.cancelled?"Остановлено":stats.value?"Готово":"Ожидание");
let off:(()=>void)|undefined;
async function catalog(path:string|null){
 const [base,list]=await invoke<[string,[string,string][]]>("terrain_catalog",{root:path});
 root.value=base;entries.value=list;weights.value=Object.fromEntries(list.map(([id])=>[id,Number(id==="open-field")]));
 if(list.length&&!sum.value)weights.value[list[0][0]]=1;
 query.value="";error.value="";
}
onMounted(async()=>{
 try{
 off=await listen<Stats>("dataset-progress",e=>{if(running.value)stats.value=e.payload});
 output.value=await invoke<string>("default_output_dir");ready.value=true;
 await catalog(null);
 }catch(e){error.value=String(e)}
});
onUnmounted(()=>off?.());
async function choose(input:boolean){
 try{
 const path=await open({directory:true,multiple:false});
 if(typeof path!=="string")return;
 if(input)await catalog(path);else output.value=path;
 }catch(e){error.value=String(e)}
}
const imported = ref<Record<string,any>>();
async function importPlan(event:Event){
 const input=event.target as HTMLInputElement;
 try{
   const file=input.files?.[0];
   if(!file)return;
   const plan=JSON.parse(await file.text());
   if(!Array.isArray(plan.shots)||!plan.shots.length||!Number.isInteger(plan.terrains)||!plan.weights)
     throw new Error("Выберите JSON-план симулятора или plan.json из датасета");
   imported.value=plan;
   error.value="";
 }catch(e){error.value=String(e)}finally{input.value=""}
}
async function start(){
 if(running.value)return;
 goal.value=imported.value ? imported.value.terrains*imported.value.shots.length : total.value;running.value=true;error.value="";stats.value=undefined;
 try{
 folder.value=await join(output.value,"dataset-"+Date.now());
 const plan=imported.value??{...form,validation:form.validation/100,transmission:form.transmission/100,noise:form.noise/100,density:auto.value?form.density:null,shots:shots.value,weights:weights.value};
 stats.value=await invoke<Stats>("generate_dataset",{root:root.value,output:folder.value,plan});
 }catch(e){error.value=String(e)}finally{running.value=false}
}
async function stop(){
 try{await invoke("cancel_generation",{jobId:"pipeline"})}catch(e){error.value=String(e)}
}
</script>

<template>
<main>
<header><div class="brand"><svg width="38" height="38" viewBox="0 0 40 40" fill="none" stroke="currentColor" stroke-width="3"><path d="M3 15 20 6 37 15 20 24Z M4 22 20 31 36 22 M7 30 20 37 33 30"/><path stroke="#f8b75b" d="M1 15h38"/></svg><h1>LiDAR <span>Dataset Runner</span></h1></div><b class="pill">{{status}}</b></header>
<form @submit.prevent="start">
<section>
<div v-if="imported"><button type="button" :disabled="running" @click="choose(true)">Папка пресетов</button> {{root}}</div>
<label>Импорт плана сканирования<input type="file" accept=".json" :disabled="running" @change="importPlan"></label>
<p v-if="imported">План из файла · территорий {{ imported.terrains }} · снимков на территорию {{ imported.shots.length }}
<button type="button" :disabled="running" @click="imported=undefined">Вернуться к настройкам</button></p>
</section>
<fieldset v-if="!imported" :disabled="running">
<section>
<h2>01 &nbsp; Территории</h2>
<div class="line"><button class="btn" type="button" @click="choose(true)">Папка пресетов</button><small :title="root">{{root||"Выберите presets"}}</small></div>
<div class="grid">
<label>Территорий<input type="number" required min="1" max="1000000" v-model.number="form.terrains"></label>
<label>Проверка, %<input type="number" required min="0" max="99" v-model.number="form.validation"></label>
<label>Seed<input type="number" required min="0" max="9007199254740991" v-model.number="form.seed"></label>
</div>
<div class="line"><input type="search" placeholder="Найти пресет" v-model="query"><button type="button" class="btn" @click="entries.forEach(([id])=>weights[id]=1)">Все поровну</button><button type="button" class="btn" @click="entries.forEach(([id])=>weights[id]=0)">Сбросить</button></div>
<div class="list">
<label v-for="[id,name] in visible" :key="id" class="weight" :title="id"><span>{{name}}</span><small>{{sum?(weights[id]*100/sum).toFixed(1):0}} %</small><input type="number" required min="0" max="1000000" v-model.number="weights[id]" :aria-label="'Вес '+name"></label>
</div>
<p>Вес 0 исключает пресет. Доля показывает вероятность выбора.</p>
</section>
<section>
<h2>02 &nbsp; Снимки с каждой территории</h2>
<div class="grid">
<label v-for="(name,id) in kinds" :key="id">{{name}}<input type="number" min="0" max="100" placeholder="0" v-model.number="amount[id]"></label>
<label>Кадров в композите<input type="number" required min="1" max="10000" v-model.number="form.frames"></label>
</div>
<p>Каждый проход даёт один XYZ. Все ракурсы территории попадут в одну выборку.</p>
</section>
<section>
<h2>03 &nbsp; Сканер</h2>
<div class="grid">
<label>Метод<select v-model="form.rays"><option :value="true">Лучи</option><option :value="false">Проекция</option></select></label>
<label>Шаг<select v-model="auto"><option :value="true">По плотности</option><option :value="false">Вручную</option></select></label>
<label v-if="auto">Цель, точек/м²<input type="number" required min="0.01" max="10000" step="any" v-model.number="form.density"></label>
<label v-else>Шаг на 10 м, м<input type="number" required min="0.001" step="any" v-model.number="form.step"></label>
<label>Поле зрения<select v-model="form.auto_fov"><option :value="true">По маршруту</option><option :value="false">Вручную</option></select></label>
<label>Горизонталь, °<input type="number" min="1" max="179" required :disabled="form.auto_fov" v-model.number="form.hfov"></label>
<label>Вертикаль, °<input type="number" min="1" max="179" required :disabled="form.auto_fov" v-model.number="form.vfov"></label>
<label>Шум, %<input type="number" min="0" max="100" required step="any" v-model.number="form.noise"></label>
<label>Отклонение, м<input type="number" min="0" required step="any" v-model.number="form.extent"></label>
<label>Просветы крон, %<input type="number" min="0" max="100" required v-model.number="form.transmission"></label>
<template v-if="form.rays">
<label>Лучей на кадр, до<input type="number" required min="1" max="8000000" v-model.number="form.budget"></label>
<label>Воксель, м<input type="number" required min="0" max="10" step="any" v-model.number="form.voxel"></label>
</template>
</div>
<p>Плотность ориентировочная. Её ограничивают дальность, угол падения и бюджет лучей. Для сфер поле зрения всегда 360° × 180°.</p>
</section>
</fieldset>
<aside>
<section>
<h2>План генерации</h2>
<div v-if="!imported" class="metrics"><div><strong>{{fmt(total)}}</strong>снимков</div><div><strong>{{fmt(split.train)}}</strong>обучение</div><div><strong>{{fmt(split.validation)}}</strong>проверка</div></div>
<div class="line"><button type="button" class="btn" :disabled="running" @click="choose(false)">Сохранить в</button><small :title="output">{{output}}</small></div>
<button v-if="running" type="button" class="btn action" @click="stop">Остановить после кадра</button>
<button v-else class="btn action" :disabled="!ready||!root||(!imported&&(!sum||!total||(form.terrains===1&&form.validation>0)))">Запустить генерацию</button>
<p v-if="form.terrains===1&&form.validation>0">Для одной территории укажите 0 % проверки.</p>
<p v-if="error" role="alert">{{error}}</p>
</section>
<section aria-live="polite">
<div class="line"><h2>Ход генерации</h2><b>{{stats?.scans||0}} / {{goal||total}}</b></div>
<progress :max="goal||total||1" :value="stats?.scans||0"></progress>
<div class="metrics"><div><strong>{{fmt(stats?.points||0)}}</strong>точек</div><div><strong>{{((stats?.bytes||0)/1048576).toFixed(1)}}</strong>МиБ</div><div><strong>{{((stats?.elapsed_ms||0)/1000).toFixed(1)}}</strong>секунд</div></div>
<p v-if="folder" class="path">{{folder}}</p>
<p v-if="!stats">{{running?"Подготовка территории и первого снимка…":"После первого снимка здесь появятся распределения пресетов, объектов и классов точек."}}</p>
<div class="charts"><div v-for="[title,counts] in groups" :key="title"><h3>{{title}}</h3>
<div v-for="(n,key) in counts" :key="key" class="bar"><span>{{display(String(key))}}</span><b>{{fmt(n)}}</b><i :style="{width:100*n/Math.max(1,...Object.values(counts))+'%'}"></i></div>
</div></div>
</section>
</aside>
</form>
</main>
</template>

<style scoped>
main{--accent:#2bc9ae;--accent-text:#071b21;max-width:1440px;margin:auto;padding:20px 3%;font-variant-numeric:tabular-nums}
header,.line,.brand,.weight,.bar{display:flex;align-items:center;justify-content:space-between;gap:12px}
header{margin-bottom:18px}.brand svg,.pill{color:var(--accent)}h1{font-size:21px}h1 span{font-weight:400;color:var(--muted)}.pill{font-size:12px;padding:6px 14px;border:1px solid var(--border);border-radius:24px}
form{display:grid;grid-template-columns:1.15fr 1fr;gap:20px;align-items:start}
section{background:var(--surface);border:1px solid var(--border);border-radius:14px;padding:19px;margin-bottom:14px}
aside{position:sticky;top:12px;min-width:0;max-height:calc(100vh - 24px);overflow:auto}
.grid,.metrics,.charts{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:12px;margin:14px 0}
label,small,p,.metrics,.bar{font-size:12px;color:var(--muted)}
input,select{margin-top:4px;color:var(--text);font-size:14px;min-width:0}
.line{margin:12px 0}.line input{margin:0}.line small{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.weight{padding:3px 0;border-bottom:1px solid var(--border);color:var(--text);font-size:13px}.weight span{flex:1}.weight input{width:80px;margin:0}
.list{max-height:175px;overflow:auto;padding-right:6px;margin-bottom:10px}
strong{display:block;font-size:clamp(16px,1.6vw,26px);color:var(--text);font-weight:600}
.action{background:var(--accent);color:var(--accent-text);width:100%;justify-content:center;font-weight:700;padding:12px}
progress{accent-color:var(--accent);width:100%;height:10px}.charts{grid-template-columns:1fr 1fr;gap:22px}.bar{position:relative;padding:9px 0 6px;align-items:end}.bar b{color:var(--text)}i{background:var(--accent);height:3px;position:absolute;bottom:0;left:0}.charts>div:nth-child(even) i{background:#e3ab5b}
.path,[role=alert]{overflow-wrap:anywhere;margin-top:10px;user-select:text}[role=alert]{color:var(--danger)}
@media(max-width:900px){form{grid-template-columns:1fr}aside{position:static;max-height:none}.grid{grid-template-columns:1fr 1fr}}
</style>
