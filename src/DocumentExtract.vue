<script setup lang="ts">
import {computed, ref, watch} from "vue";
import { ChevronLeft, ChevronRight, ScanText } from "@lucide/vue";
import { call, type Doc, type Entity } from "./api";
import { entityLabels, entityText } from "./entityText";
import { t, errorText } from "./i18n";
import FluidSelect from "./FluidSelect.vue";
const props=defineProps<{doc:Doc;page:number;literal?:string;cid?:number;session:string}>();
const emit=defineEmits<{changed:[Doc]}>();
const rows=computed(()=>props.doc.passages.filter(p=>props.doc.kind!=="pdf"||p.page===props.page));
const i=ref(0), expanded=ref(false), name=ref(""), label=ref("PER"), error=ref(""), busy=ref(false);
const area=ref<HTMLElement>();
watch([()=>props.doc.id,()=>props.page,()=>props.cid],()=>{
 i.value=Math.max(0,rows.value.findIndex(p=>p.cid===props.cid));
 expanded.value=props.doc.kind!=="note" && (!!props.cid || !["pdf","image"].includes(props.doc.kind));
 name.value="";error.value="";
},{immediate:true});
const current=computed(()=>rows.value[i.value]);
const parts=computed(()=>entityText(current.value?.text??"",props.doc.entities,props.doc.annotations??[]));
function select(){
 const s=window.getSelection();
 if(s && area.value?.contains(s.anchorNode) && area.value.contains(s.focusNode) && s.toString().trim()){
 name.value=s.toString().trim();label.value="PER";error.value="";
 }
}
function choose(e:Entity){name.value=e.name;label.value=e.label;error.value="";}
function step(delta:number){i.value+=delta;name.value="";error.value="";}
async function save(customLabel?: string){
 if(busy.value)return;
 busy.value=true;
 try{const d=await call<Doc>("document_tag",{id:props.doc.id,session:props.session,name:name.value,label:customLabel??label.value});emit("changed",d);name.value="";}
 catch(e){error.value=errorText(e)}finally{busy.value=false}
}
</script>
<template><section v-if="current" class="page-extract">
<button class="extract-heading" :aria-expanded="expanded" @click="expanded=!expanded"><ScanText :size="18" aria-hidden="true"/>{{doc.kind==='note'?t('ui.tagWords'):doc.kind==='pdf'?t('ui.pageText'):t('ui.documentText')}}<span>{{expanded?t('ui.hide'):t('ui.show')}}</span></button>
<template v-if="expanded"><div class="extract-nav"><span>{{t('ui.extractOf',{n:i+1,total:rows.length})}}</span><button :aria-label="t('ui.prevExtract')" :disabled="i===0" @click="step(-1)"><ChevronLeft aria-hidden="true"/></button><button :aria-label="t('ui.nextExtract')" :disabled="i+1>=rows.length" @click="step(1)"><ChevronRight aria-hidden="true"/></button></div>
<blockquote v-if="literal && current.cid===cid" class="quoted"><small>{{t('ui.quotedSentence')}}</small><p><mark>{{literal}}</mark></p></blockquote>
<div class="passages" ref="area" @mouseup="select" @keyup="select"><p :class="{quoted:current.cid===cid}"><template v-for="(part,k) in parts" :key="k"><button v-if="part.entity" class="doc-chip entity-pill" :data-kind="part.entity.label" :title="entityLabels[part.entity.label]" @click="choose(part.entity)">{{part.text}}</button><template v-else>{{part.text}}</template></template></p></div>
<small v-if="current.uncertain">{{t('app.uncertainReading')}}</small>
<p v-if="!name" class="secondary">{{t('ui.tagHelp')}}</p>
<form v-else @submit.prevent="save()"><strong>{{name}}</strong><FluidSelect v-model="label" :aria-label="t('ui.entityType')" :options="Object.entries(entityLabels).map(([value,label])=>({value,label}))" /><button class="control" :disabled="busy">{{t('common.save')}}</button><button type="button" class="plain-action" :disabled="busy" @click="save('NONE')">{{t('voice.notAnEntity')}}</button><button type="button" @click="name=''">{{t('common.cancel')}}</button></form>
<p v-if="error" role="alert">{{error}}</p></template></section></template>
