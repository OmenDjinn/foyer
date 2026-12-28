// Injects keyboard/pointer input into a (nested) KWin through its EIS socket. FD from argv[1]; commands on stdin: k=shift tap, m=pointer wiggle, b=left click, c=Ctrl+Alt+Shift+F12 chord, r=Right tap, e=Return tap, R=Right held 1.5 s (the client repeats it), f=F10 tap, F=Shift+F10 tap, E=Return held 1.5 s, q=quit
#include <libei.h>
#include <linux/input-event-codes.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
#include <time.h>
static uint64_t now_us(void){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec*1000000ull+t.tv_nsec/1000;}
int main(int c,char**v){
 struct ei*ei=ei_new_sender(NULL); ei_configure_name(ei,"lco-test-inject");
 if(ei_setup_backend_fd(ei,atoi(v[1]))){fprintf(stderr,"setup fail\n");return 1;}
 struct ei_device*kb=NULL,*pt=NULL; int seq=1;
 struct pollfd p[2]={{ei_get_fd(ei),POLLIN,0},{0,POLLIN,0}};
 for(;;){
  poll(p,2,-1);
  if(p[0].revents){ ei_dispatch(ei); struct ei_event*e;
   while((e=ei_get_event(ei))){
    switch(ei_event_get_type(e)){
     case EI_EVENT_SEAT_ADDED: ei_seat_bind_capabilities(ei_event_get_seat(e),EI_DEVICE_CAP_KEYBOARD,EI_DEVICE_CAP_POINTER,NULL); break;
     case EI_EVENT_DEVICE_ADDED: { struct ei_device*d=ei_event_get_device(e); ei_device_ref(d);
        if(ei_device_has_capability(d,EI_DEVICE_CAP_KEYBOARD))kb=d; if(ei_device_has_capability(d,EI_DEVICE_CAP_POINTER))pt=d; fprintf(stderr,"device added\n"); break;}
     case EI_EVENT_DEVICE_RESUMED: ei_device_start_emulating(ei_event_get_device(e),seq++); fprintf(stderr,"resumed\n"); if(ei_event_get_device(e)==kb)fprintf(stderr,"keyboard resumed\n"); break;
     case EI_EVENT_DISCONNECT: return 0;
     default: break; }
    ei_event_unref(e);} }
  if(p[1].revents){ char b[16]; ssize_t n=read(0,b,sizeof b); if(n<=0)return 0;
   for(int i=0;i<n;i++){
    if(b[i]=='k'&&kb){ ei_device_keyboard_key(kb,KEY_LEFTSHIFT,true); ei_device_frame(kb,now_us()); ei_device_keyboard_key(kb,KEY_LEFTSHIFT,false); ei_device_frame(kb,now_us()); fprintf(stderr,"key sent\n"); }
    if(b[i]=='m'&&pt){ ei_device_pointer_motion(pt,1,1); ei_device_frame(pt,now_us()); ei_device_pointer_motion(pt,-1,-1); ei_device_frame(pt,now_us()); fprintf(stderr,"motion sent\n"); }
    if(b[i]=='b'&&pt){ ei_device_button_button(pt,BTN_LEFT,true); ei_device_frame(pt,now_us()); ei_device_button_button(pt,BTN_LEFT,false); ei_device_frame(pt,now_us()); fprintf(stderr,"button sent\n"); }
    if(b[i]=='c'&&kb){ int mods[3]={KEY_LEFTCTRL,KEY_LEFTALT,KEY_LEFTSHIFT};
      for(int j=0;j<3;j++){ ei_device_keyboard_key(kb,mods[j],true); ei_device_frame(kb,now_us()); }
      ei_device_keyboard_key(kb,KEY_F12,true); ei_device_frame(kb,now_us());
      ei_device_keyboard_key(kb,KEY_F12,false); ei_device_frame(kb,now_us());
      for(int j=2;j>=0;j--){ ei_device_keyboard_key(kb,mods[j],false); ei_device_frame(kb,now_us()); }
      fprintf(stderr,"chord sent\n"); }
    if((b[i]=='r'||b[i]=='e')&&kb){ int key=b[i]=='r'?KEY_RIGHT:KEY_ENTER; ei_device_keyboard_key(kb,key,true); ei_device_frame(kb,now_us()); ei_device_keyboard_key(kb,key,false); ei_device_frame(kb,now_us()); fprintf(stderr,"tap %c sent\n",b[i]); }
    if(b[i]=='R'&&kb){ ei_device_keyboard_key(kb,KEY_RIGHT,true); ei_device_frame(kb,now_us()); ei_dispatch(ei); usleep(1500000); ei_device_keyboard_key(kb,KEY_RIGHT,false); ei_device_frame(kb,now_us()); fprintf(stderr,"held R sent\n"); }
    if((b[i]=='f'||b[i]=='F')&&kb){ if(b[i]=='F'){ ei_device_keyboard_key(kb,KEY_LEFTSHIFT,true); ei_device_frame(kb,now_us()); }
      ei_device_keyboard_key(kb,KEY_F10,true); ei_device_frame(kb,now_us()); ei_device_keyboard_key(kb,KEY_F10,false); ei_device_frame(kb,now_us());
      if(b[i]=='F'){ ei_device_keyboard_key(kb,KEY_LEFTSHIFT,false); ei_device_frame(kb,now_us()); }
      fprintf(stderr,"tap %c sent\n",b[i]); }
    if(b[i]=='E'&&kb){ ei_device_keyboard_key(kb,KEY_ENTER,true); ei_device_frame(kb,now_us()); ei_dispatch(ei); usleep(1500000); ei_device_keyboard_key(kb,KEY_ENTER,false); ei_device_frame(kb,now_us()); fprintf(stderr,"held E sent\n"); }
    if(b[i]=='q')return 0; }
   ei_dispatch(ei);} } }
