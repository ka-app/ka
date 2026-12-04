<script setup lang="ts">
import {computed, ref, watch} from "vue";
import {ArrowUpRight, Pencil} from "@lucide/vue";
import {call} from "./api";
import { t, errorText, intlLocale } from "./i18n";
import FluidSelect from "./FluidSelect.vue";
type Fields = {subject:string; value:string; date?:string; documentDate?:string; actor?:string; recipient?:string; due?:string; state?:string};
type Fact = {id:number; item:string; title:string; kind:string; fields:Fields; review:string; quote:string; cid:number|null; imported:number|null; page:number};
const props=defineProps<{session:string;space:string}>();
const emit=defineEmits<{source:[string,number]}>();
type View="timeline"|"commitments"|"comparisons";
const views:View[]=["timeline","commitments","comparisons"];
const facts=ref<Fact[]>([]), view=ref<View>("timeline"), rejected=ref(false), editing=ref<number>(),
  draft=ref<Fields>({subject:"",value:""}), issue=ref(""), loading=ref(true), saving=ref(false);
let epoch=0;
async function refresh(){
  const stamp=++epoch;
  loading.value=true;issue.value="";editing.value=undefined;facts.value=[];
  try{
    const rows=await call<Fact[]>("facts",{session:props.session,space:props.space||null});
    if(stamp===epoch)facts.value=rows;
  }catch(e){if(stamp===epoch)issue.value=errorText(e)}finally{if(stamp===epoch)loading.value=false;}
}
watch(()=>[props.session,props.space],refresh,{immediate:true});
const groups=computed(()=>{
  const map=new Map<string,Fact[]>();
  for(const f of facts.value){
    if(!rejected.value && f.review==="rejeté")continue;
    if((view.value==="commitments")!==(f.kind==="engagement"))continue;
    const key=f.kind+" · "+(f.fields.subject || f.title);
    const rows=map.get(key)??[];rows.push(f);map.set(key,rows);
  }
  return [...map.entries()].map(([title,rows])=>({title,rows:rows.sort((a,b)=>(a.fields.date||"~").localeCompare(b.fields.date||"~")||a.id-b.id)}));
});
const comparisons=computed(()=>groups.value.flatMap(g=>g.rows.flatMap((a,i)=>g.rows.slice(i+1).filter(b=>
  a.cid && b.cid && a.review!=="rejeté" && b.review!=="rejeté" && a.fields.value!==b.fields.value).map(b=>({
  title:g.title,a,b,kind:!a.fields.date||!b.fields.date?t("evidence.toCheck"):
    a.fields.date!==b.fields.date?t("evidence.change"):a.kind==="décision"?t("evidence.contradiction"):t("evidence.toCheck")
})))));
function edit(f:Fact){editing.value=f.id;draft.value={...f.fields};}
async function review(f:Fact,status:string,fields=f.fields){
  saving.value=true;
  try{await call("fact_review",{session:props.session,id:f.id,review:status,fields});await refresh();}
  catch(e){issue.value=errorText(e)}finally{saving.value=false}
}
function show(f:Fact){if(f.cid)emit("source",f.item,f.cid);}
const reviewName=(r:string)=>({"proposé":t("evidence.proposed"),"confirmé":t("evidence.confirmed"),"rejeté":t("evidence.rejected")} as Record<string,string>)[r]??r;
const states=["à faire","fait","annulé","sans information"];
const stateName=(s:string)=>({"à faire":t("evidence.stateTodo"),"fait":t("evidence.stateDone"),"annulé":t("evidence.stateCancelled"),"sans information":t("evidence.stateUnknown")} as Record<string,string>)[s]??s;
</script>
<template>
<section class="evidence-view">
  <header><nav class="switcher" :aria-label="t('evidence.title')"><button v-for="v in views" :key="v" :class="{on:view===v}" :aria-pressed="view===v" @click="view=v">{{t(`evidence.view_${v}`)}}</button></nav>
  <label><input type="checkbox" v-model="rejected"> {{t('evidence.includeRejected')}}</label></header>
  <p v-if="issue" role="alert">{{issue}}</p><p v-if="loading" role="status">{{t('evidence.loading')}}</p>
  <template v-else-if="view==='comparisons'">
    <p v-if="!comparisons.length">{{t('evidence.noPairs')}}</p>
    <article v-for="pair in comparisons" :key="pair.a.id+'-'+pair.b.id"><h3>{{pair.title}}</h3><p>{{pair.kind}}</p>
      <div class="compare-facts"><blockquote v-for="f in [pair.a,pair.b]" :key="f.id"><strong>{{f.fields.value}}</strong> · {{f.fields.date||t('evidence.unknownDate')}}<p>{{f.quote}}</p><button class="source-jump" @click="show(f)">{{f.title}} <ArrowUpRight aria-hidden="true"/></button></blockquote></div>
    </article>
  </template>
  <template v-else><p v-if="!groups.length">{{t('evidence.noFacts')}}</p>
    <section v-for="g in groups" :key="g.title"><h3>{{g.title}}</h3>
      <article v-for="f in g.rows" :key="f.id">
        <small>{{f.cid ? reviewName(f.review) : t('evidence.recheck')}} · {{f.fields.date||t('evidence.unknownDate')}}</small>
        <h4>{{f.fields.value}}</h4>
        <p v-if="f.kind==='engagement'">{{f.fields.actor||t('evidence.unknownActor')}} → {{f.fields.recipient||t('evidence.unknownRecipient')}} · {{t('evidence.due',{due:f.fields.due||t('evidence.unknown')})}} · {{stateName(f.fields.state||'sans information')}}</p>
        <blockquote>{{f.quote}}</blockquote>
        <button class="source-jump" :disabled="!f.cid" @click="show(f)">{{f.title}}<span v-if="f.page"> · {{t('common.page',{n:f.page})}}</span><ArrowUpRight aria-hidden="true"/></button>
        <p class="secondary">{{t('evidence.documentDate')}} · {{f.fields.documentDate||t('evidence.unknownDate')}}<br>{{t('evidence.imported')}} · {{f.imported?new Date(f.imported*1000).toLocaleDateString(intlLocale):t('evidence.unknownDate')}}</p>
        <form v-if="editing===f.id" @submit.prevent="review(f,'confirmé',draft)">
          <label>{{t('evidence.subject')}}<input v-model.trim="draft.subject" required></label><label>{{t('evidence.value')}}<input v-model.trim="draft.value" required></label>
          <label>{{t('evidence.factDate')}}<input v-model="draft.date" type="date"></label><label>{{t('evidence.documentDate')}}<input v-model="draft.documentDate" type="date"></label>
          <template v-if="f.kind==='engagement'"><label>{{t('evidence.actor')}}<input v-model.trim="draft.actor"></label><label>{{t('evidence.recipient')}}<input v-model.trim="draft.recipient"></label>
          <label>{{t('evidence.dueLabel')}}<input type="date" v-model="draft.due"></label><label>{{t('evidence.state')}}<FluidSelect :model-value="draft.state ?? ''" full :aria-label="t('evidence.state')" :options="states.map((s)=>({value:s,label:stateName(s)}))" @update:model-value="(v)=>draft.state=v" /></label></template>
          <button class="control" :disabled="saving || !f.cid">{{t('evidence.confirmFix')}}</button><button type="button" @click="editing=undefined">{{t('common.cancel')}}</button>
        </form>
        <div v-else class="fact-actions"><button :disabled="saving||!f.cid" @click="edit(f)"><Pencil :size="14" aria-hidden="true"/> {{t('evidence.fix')}}</button><button v-if="f.review!=='confirmé'" :disabled="saving||!f.cid" @click="review(f,'confirmé')">{{t('common.confirm')}}</button><button v-if="f.review!=='rejeté'" :disabled="saving" @click="review(f,'rejeté')">{{t('evidence.reject')}}</button></div>
      </article>
    </section>
  </template>
</section>
</template>
<style scoped>
.evidence-view{max-width:58rem;margin:1.5rem auto;padding:0 1rem}.evidence-view header,.fact-actions{display:flex;gap:.7rem;align-items:center;flex-wrap:wrap}.evidence-view header{justify-content:space-between}.evidence-view article{padding:1rem 1.2rem;border:1px solid var(--line,light-dark(#e2e2e5, #393939));border-radius:14px;margin:.7rem 0}.evidence-view h4{font-size:1.1rem;margin:.5rem 0}.evidence-view blockquote{border-left:2px solid light-dark(#9a9aa2, #777);margin:.8rem 0;padding:.2rem .8rem}.compare-facts,.evidence-view form{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,14rem),1fr));gap:.8rem}.evidence-view form label{display:grid;gap:.3rem}.fact-actions button{display:inline-flex;gap:.35rem;align-items:center}
</style>
