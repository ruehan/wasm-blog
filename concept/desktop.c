/* Galpi OS concept. Both HTTP and display hosts load exactly this module. */
typedef unsigned int u32;
typedef unsigned char u8;
#define EXPORT(name) __attribute__((export_name(#name)))
#define COUNT(a) ((int)(sizeof(a)/sizeof(*(a))))
#define T(font,literal) literal
enum {SM, UI, BODY, HD, NARROW, BRAND};
typedef struct { unsigned key, offset; u8 w,h; signed char left,top,advance; } Glyph;
#include "atlas.h"

static int min(int a,int b){return a<b?a:b;}
static int max(int a,int b){return a>b?a:b;}
static int equal(const char*a, const char*b){
    while (*a && *a==*b) {a++;b++;}
    return *a==*b;
}
static char incoming[2049];
static const char *paths[] = {"/posts/sunset/","/posts/walk/","/posts/windows/","/about/","/system/"};
EXPORT(buffer) char* buffer(void){ return incoming; }
EXPORT(route) int route(void) {
    for(char *p=incoming;*p;p++) if(*p=='?' || *p=='#'){*p=0;break;}
    if(equal(incoming,"/")) return 0;
    for(int i=0;i<COUNT(paths);i++) if(equal(incoming,paths[i])) return i;
    return COUNT(paths);
}
/* Select the boot file and stamp its ID into the otherwise inert transport envelope. */
static char document[1000000], response[1000000];
static int sent;
EXPORT(document) char* inputDocument(void){return document;}
EXPORT(response) char* outputDocument(void){return response;}
EXPORT(length) int length(void){return sent;}
EXPORT(mime) const char *mime(void){return "text/html; charset=utf-8";}
static int request(int size, const char*method){
    sent=0;
    if(!equal(method,"GET") && !equal(method,"HEAD"))return 405;
    if(size<0 || size>(int)sizeof(document))return 500;
    int entry=route();
    if(equal(method,"GET")){
        for (int i=0;i<size;i++)response[i]=document[i];
        static const char marker[]="data-entry=\"-\"";
        for(int i=0;i+COUNT(marker)-1<=size;i++){
            int j=0;
            while(marker[j]&&document[i+j]==marker[j])j++;
            if(!marker[j]){response[i+j-2]='0'+entry;break;}
        }
        sent=size;
    }
    return entry==COUNT(paths)?404:200;
}
static char method[32];
EXPORT(method) char* method_buffer(void){return method;}
EXPORT(handle) int handle(int size){return request(size,method);}

enum { MAX_W=1920, MAX_H=1440 };
static u32 mainBuffer[4*MAX_W*MAX_H];
static u32 *pixels=mainBuffer;
static u32 preview[4*1040*680];
static int stride;
static int w,h,dark,level,booting;
typedef struct {int x,y,dx,dy;} Rect;
static Rect clip;
static int clamp(int n,int a,int b){return max(a,min(n,b));}
static int contains(Rect r,int x,int y){return x>=r.x&&y>=r.y&&x<r.x+r.dx&&y<r.y+r.dy;}
static Rect intersect(Rect a,Rect b){
    int x=max(a.x,b.x),y=max(a.y,b.y);
    return (Rect){x,y,min(a.x+a.dx,b.x+b.dx)-x,min(a.y+a.dy,b.y+b.dy)-y};
}
static u32 paper,ink,muted,sidebar,line,accent,tint,white,blue,button,selectBg;
static u32 rgb(u32 c){return 0xff000000 | (c>>16) | (c&0xff00) | ((c&255)<<16);}
static void theme(void){
    paper=dark?0x242424:0xffffff; ink=dark?0xf7f7fa:0x24252a; muted=dark?0xb8b8c1:0x64666e;
    sidebar=dark?0x303033:0xf2f2f4; line=dark?0x424246:0xdfdfe3;
    accent=dark?0x8dbbff:0x155db8; tint=dark?0x293d5c:0xe1edff;
    white=0xffffff; blue=dark?0x246cc3:0x1c67cb;
    button=dark?0x3d3d41:0xededf0;selectBg=dark?0x414b5e:0xdde7f7;
}
EXPORT(frame) u32* frame(void){return pixels;}
EXPORT(width) int width(void){return w;}
EXPORT(height) int height(void){return h;}
static void rect(int x,int y,int dx,int dy,u32 color){
    u32 value=rgb(color);
    int x1=max(clip.x,x)*2,x2=min(x+dx,clip.x+clip.dx)*2,y2=min(y+dy,clip.y+clip.dy)*2;
    if(x2<=x1)return;
    for(int j=max(clip.y,y)*2;j<y2;j++){
        u32 *p=pixels+2*stride*j;
        for(int i=x1;i<x2;i++)p[i]=value;
    }
}
static int decode(const char **s){
    const u8*p=(const u8*)*s;int code=*p++;
    if(code>=224){code=((code&15)<<12)|((p[0]&63)<<6)|(p[1]&63);p+=2;}
    else if(code>=192){code=((code&31)<<6)|(*p++&63);}
    *s=(const char*)p;return code;
}
static const Glyph* glyph(int f,int ch){
    unsigned key=f*65536+ch;
    int low=0,high=COUNT(glyphs);
    while(low<high){int mid=(low+high)/2;
        if(glyphs[mid].key<key)low=mid+1;else high=mid;}
    return (low<COUNT(glyphs) && glyphs[low].key==key)?&glyphs[low]:0;
}
static int measure(int f,const char *s){
    int x=0;while(*s){const Glyph*g=glyph(f,decode(&s)); if(g)x+=g->advance;}
    return (x+1)/2;
}
static u32 blend(u32 bg,u32 fg,int a){
    int b=256-a;
    u32 pair=(((bg&0xff00ff)*b+(fg&0xff00ff)*a)>>8)&0xff00ff;
    return 0xff000000|pair|((((bg&0xff00)*b+(fg&0xff00)*a)>>8)&0xff00);
}
static void stamp(const Glyph*g,int x,int y,u32 color){
    x+=g->left;y-=g->top;
    const u8*mask=masks+g->offset;
    for(int j=0;j<g->h;j++){
        if(y+j<clip.y*2 || y+j>=(clip.y+clip.dy)*2)continue;
        for(int i=0;i<g->w;i++){
            if(x+i<clip.x*2 || x+i>=(clip.x+clip.dx)*2)continue;
            int off=j*g->w+i;
            int a=(mask[off>>1]>>((off&1)?0:4))&15;
            if(a){u32 *p=pixels+(y+j)*2*stride+x+i;*p=a==15?color:blend(*p,color,17*a);}
        }
    }
}
static int text(int f,int x,int cy,const char*s,u32 color){
    int cur=x*2,baseline=cy*2+sizes[f]*7/10;
    while(*s){const Glyph*g=glyph(f,decode(&s));if(g){
        stamp(g,cur,baseline,rgb(color));cur+=g->advance;}}
    return (cur+1)/2;
}
static void center(int f,int x,int cy,const char*s,u32 color){text(f,x-measure(f,s)/2,cy,s,color);}
static int prose(int x,int y,int width,const char*s,int draw){
    int cursor=x*2;
    while(*s){
        if(*s==' '){
            const char *next=s+1;int need=glyph(BODY,' ')->advance;
            while(*next&&*next!=' '){const Glyph*g=glyph(BODY,decode(&next));if(g)need+=g->advance;}
            if(cursor+need>(x+width)*2){cursor=x*2;y+=28;s++;continue;}
        }
        const Glyph*g=glyph(BODY,decode(&s));if(!g)continue;
        if(cursor+g->advance>(x+width)*2){cursor=x*2;y+=28;}
        if(draw)stamp(g,cursor,y*2+12,rgb(ink));
        cursor+=g->advance;
    }
    return y+22;
}

/* Indexed pixel illustration. All three palettes remap the same 320 × 108 scene. */
enum {AW=320,AH=108};
static u8 art[AH][AW];
static const u32 colors[]={0x181b42,0x292756,0x44326b,0x644786,0x82549c,0x9869ac,
    0xbb7fb5,0xe18eaf,0xf99293,0xff9c81,0xffaf76,0xffc17a,0xffd68b,0xffe7a2,0xfff2be,0xfffbe0};
static const int map[3][16]={{0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15},
    {0,0,2,2,4,4,6,6,8,8,10,10,12,12,15,15},
    {0,0,0,0,4,4,4,4,10,10,10,10,15,15,15,15}};
static unsigned seed;
static int randomN(int n){seed=1664525u*seed+1013904223u;return (seed>>8)%n;}
static void patch(int x,int y,int width,int height,int color){
    for(int j=max(0,y);j<min(AH,y+height);j++)
        for(int i=max(x,0);i<min(AW,x+width);i++) art[j][i]=color;
}
static int dist(int x){return x<0?-x:x;}
static void cloud(int x,int y,int width,int ht,int main,int lit){
    for(int i=0;i<width;i+=2){
        int h1=max(0,ht-dist(i-width*3/5)*ht*4/width);
        int h2=max(0,(ht*7/10)-dist(i-width/3)*ht*3/width);
        int h3=max(0,(ht/2)-dist(i-width*4/5)*ht*3/width);
        int tall=max(max(h1,h2),h3)+randomN(2)+1;
        patch(x+i,y-tall,2,tall,main);
        if(randomN(4))patch(x+i,y,2,1,lit);
    }
    patch(x+width/2,y+2,width/3,1,lit);
}
static void scene(void){
    seed=17;
    for(int y=0;y<72;y++){
        int c=4+y/8;patch(0,y,AW,1,c);
        for(int x=0;x<AW;x++){
            int d=(x-206)*(x-206)+(y-49)*(y-49);
            if(d<34*34 && c>=7)art[y][x]=c+1;
            if(d<23*23 && c>=7)art[y][x]=c+2;
            if(d<=17*17)art[y][x]=y<48?15:14;
        }
    }
    cloud(-12,18,82,12,5,8);cloud(56,25,48,5,6,9);cloud(230,12,72,10,5,7);
    cloud(263,29,80,14,6,9);cloud(113,32,61,4,7,10);cloud(11,39,49,5,7,10);
    cloud(128,45,40,3,8,11);cloud(218,43,56,4,8,11);
    patch(177,51,22,1,12);patch(214,55,30,1,11);
    for(int i=0;i<24;i++)patch(randomN(AW),randomN(40)+15,randomN(14)+3,1,9);
    for(int x=0;x<AW;x++){
        int v=59-min(14,dist(x-195)/8)+randomN(2);
        patch(x,v,1,72-v,6);
        int m=63-max(0,22-dist(78-x)/3)-max(0,13-dist(273-x)/4)+randomN(2);
        patch(x,m,1,72-m,4);
    }
    /* Tower on the ridge. */
    patch(78,22,1,25,2);patch(77,34,3,3,2);patch(76,30,5,4,2);patch(77,31,3,1,11);
    patch(78,22,1,1,14);patch(75,42,7,2,2);
    for(int layer=0;layer<2;layer++){
        for(int x=-3;x<AW;){
            int dx=3+randomN(7),dy=5+randomN(8)+min(11,dist(x-198)/10);
            int cy=74-dy+layer*4;
            patch(x,cy,dx,75-cy,layer?2:3);
            patch(x+1,cy-2,dx/2,2,layer?2:3);
            for(int i=x+1;i<x+dx-1;i+=2)for(int j=cy+1;j<71;j+=3){
                if(!randomN(4))patch(i,j,1,1,randomN(3)?7:12);
            }
            x+=dx+randomN(2);
        }
    }
    patch(0,71,AW,3,1);
    for(int x=1;x<AW;x+=2+randomN(4))patch(x,71,1+randomN(2),1,12);
    for(int y=74;y<AH;y++){
        int v=y-74;
        patch(0,y,AW,1,6-v/9);
        for(int j=0;j<44;j++)patch(randomN(AW),y,randomN(10)+1,1,randomN(5)+2);
        for(int j=0;j<8;j++)patch(179+randomN(47)-v/4,y,randomN(11)+1,1,randomN(4)+7);
        for(int j=0;j<4;j++)patch(199+randomN(14)-v/6,y,randomN(6)+2,1,randomN(5)+10);
    }
    /* Train and bridge. */
    for(int x=0;x<152;x+=29){
        patch(x,75,4,12,1);patch(x-2,75,8,3,1);
        patch(x-3,86,9,2,2);patch(x-2,88,5,1,3);
    }
    patch(0,73,155,4,0);patch(0,72,155,1,2);
    for(int x=6;x<110;x+=27){
        patch(x,65,26,7,1);patch(x+1,65,24,1,6);patch(x,70,26,1,8);
        for(int p=2;p<24;p+=4)patch(x+p,67,3,2,randomN(3)?12:9);
    }
    for(int i=0;i<4;i++){
        int x=122+i*6,y=21+(i*7)%9;
        patch(x,y,1,1,1);patch(x+1,y+1,1,1,1);patch(x+2,y,1,1,1);
    }
    for(int j=0;j<2;j++){
        int x=20+260*j,y=24-10*j;
        patch(x,y,3,AH-y,0);patch(x-8,y+3,18,1,0);patch(x-6,y+7,14,1,0);
        patch(x-6,y+1,1,3,0);patch(x+6,y+1,1,3,0);
        for(int i=j?-49:-20;i<(j?40:54);i++){
            int yy=y+4+(i<0?(-i)/3:i/3);
            if(j && i>0)yy=y+4-i/4;
            patch(x+i,yy,1,1,0);
            patch(x+i,yy+5,1,1,1);
        }
        int farX=j?231:73,farY=j?34:45;
        patch(farX,farY-2,1,30,1);
        patch(farX-3,farY,7,1,1);patch(farX-3,farY+5,7,1,1);
    }
    for(int i=0;i<AW;i++){
        int dy=max(0,max(20-i/4,(i-238)/3));
        if(dy)patch(i,AH-dy-randomN(5),1,dy+5,0);
    }
}
static void landscape(int x,int y,int width,int height){
    int by[AW+1];
    for(int i=0;i<=AW;i++)by[i]=i*width/AW;
    for(int j=0;j<AH;j++){
        int top=j*height/AH;
        for(int i=0;i<AW;i++)rect(x+by[i],y+top,by[i+1]-by[i],(j+1)*height/AH-top,colors[map[level][art[j][i]]]);
    }
}

/* Accessible names and hit regions are emitted by the same layout pass as the pixels. */
static const char *titles[]={T(HD,"노을은 몇 가지 색이면 될까?"),T(HD,"한 정거장 먼저 내리기"),
    T(HD,"읽기에 필요한 창 하나"),T(HD,"갈피를 만드는 사람"),T(HD,"이 화면이 켜지기까지"),T(HD,"파일을 찾을 수 없어요")};
static const char *files[]={T(SM,"sunset.md"),T(SM,"walk.md"),T(SM,"windows.md"),T(SM,"about.txt"),T(SM,"system.log"),T(SM,"404.log")};
static const char *dates[]={T(SM,"12.18   실험 노트"),T(SM,"12.07   일상"),T(SM,"11.24   제작기")};
static const char *meta[]={T(SM,"실험 노트    /    2026. 12. 18"),T(SM,"일상    /    2026. 12. 07"),T(SM,"제작기    /    2026. 11. 24"),
    T(SM,"소개    /    갈피 OS"),T(SM,"시스템    /    WebAssembly"),T(SM,"404    /    갈피 OS")};
static const char *body[]={
    T(BODY,"퇴근길에 본 한강을 열여섯 색으로 그렸다. 네 가지 색만 남겨도 강물에 비친 노을이 보일까?"),
    T(BODY,"요즘은 집에 가는 버스에서 한 정거장 먼저 내린다. 정류장부터 집까지 걸어서 십 분. 늘 창문으로만 보던 작은 가게들의 이름을 이제는 몇 개 안다."),
    T(BODY,"처음엔 이 바탕화면에 창을 일곱 개나 띄웠다. 시계도 있었고, 날씨도 있었고, 부지런히 깜박이는 터미널도 있었다. 정작 첫 글을 찾는 데 한참이 걸렸다."),
    T(BODY,"걷다가 본 풍경을 그리고, 만들다가 알아낸 것을 쓴다. 갈피는 그렇게 모은 그림과 글을 한곳에 두려고 만든 작은 컴퓨터다."),
    T(BODY,"첫 화면의 책갈피부터 지금 읽는 한글까지, 이 창의 모든 픽셀은 Wasm 메모리에서 그려졌다."),
    T(BODY,"이 주소에 해당하는 글이 글 서랍에 없다. 최근 글부터 다시 읽을 수 있다.")};
static const char *more[]={
    "",
    T(BODY,"오늘은 유리창에 손으로 쓴 ‘귤 한 봉지’라는 글씨를 봤다. 집에 도착했을 때 손에는 귤이 있었고, 버스에서는 보이지 않던 골목이 하나 더 생겼다."),
    T(BODY,"그래서 글 서랍을 읽기 창 안으로 옮겼다. 왼쪽 목록을 접으면 글만 남는다. 팔레트처럼 가끔 쓰는 도구만 그때그때 꺼내 쓴다."),
    T(BODY,"글 서랍의 첫 글에는 팔레트를 넣어 두었다. 그림을 몇 가지 색으로 기억하고 싶은지 직접 골라 볼 수 있다."),
    T(BODY,"브라우저는 모듈을 시작하고 입력과 화면을 연결한다. 갈피가 글을 고르고 창을 배치한 뒤, 완성된 화면을 브라우저에 넘긴다."),""};

#include "graphics.h"
enum { DESKTOP=-1, SHELL=-2, PANEL=38, HEADER=50 };
enum { NORMAL, OVERVIEW, LAUNCHER, SETTINGS, CALENDAR };
enum {
    ACTIVITY=1, DATE, QUICK, THEME, ARRANGE, REBOOT, GRID_APPS, PREV_MONTH, NEXT_MONTH,
    NAV, FAVORITES, FAVOR, TOOL, HOME, APP_INFO, PROFILE, EMPTY,
    POST=20, COLOR=30, LAUNCH=40, THUMB=50, DRAG=60, HIDE=70, ZOOM=80, QUIT=90,
    SURFACE=100, DAYS=110, TOGGLE_MENU=120
};
typedef struct {Rect r;int id;const char*label;int owner;} Hit;
typedef struct {Rect frame;int live,hidden,zoom;} Window;
static Window win[APPS];
static int order[APPS], drawing, mode, stages, initial, served, lastRoute;
static int post,marks,starOnly,collapse,themePref,night,focusId,hoverId;
static int year,month,today,minute,calOffset;
static int moving=-1,startX,startY,startTime,dragged,lastClick=-1,lastTime;
static Rect origin;
static Hit hits[96], controls[96];
static int count,nControls,offscreen;
static const char *appName[]={T(UI,"글 서랍"),T(UI,"팔레트"),T(UI,"소개"),T(UI,"시스템 정보")};
static const char *windowName[]={T(UI,"갈피"),T(UI,"팔레트"),T(UI,"갈피를 만드는 사람"),T(UI,"시스템 정보")};
static const char *labelClose[]={T(SM,"글 서랍 닫기"),T(SM,"팔레트 닫기"),T(SM,"소개 닫기"),T(SM,"시스템 정보 닫기")};
static const char *labelMin[]={T(SM,"글 서랍 최소화"),T(SM,"팔레트 최소화"),T(SM,"소개 최소화"),T(SM,"시스템 정보 최소화")};
static const char *labelDash[]={T(SM,"글 서랍 실행"),T(SM,"팔레트 실행"),T(SM,"소개 실행"),T(SM,"시스템 정보 실행")};
static int front(void){
    for(int j=APPS-1;j>=0;j--){int i=order[j];if(win[i].live&&!win[i].hidden)return i;}
    return -1;
}
static int activeDoc(void){
    for(int j=APPS-1;j>=0;j--){int i=order[j];
        if(win[i].live&&!win[i].hidden&&i!=PALETTE)return i==BOOKS?post:(i==BIO?3:4);}
    return post;
}
static void raiseWindow(int app){
    int i=0;while(i<APPS && order[i]!=app)i++;
    for(;i<APPS-1;i++)order[i]=order[i+1];
    order[APPS-1]=app;
    win[app].live=1;win[app].hidden=0;
}
static void hit(int x,int y,int dx,int dy,int id,const char*label){
    if(offscreen||count>=COUNT(hits))return;
    Rect r=intersect(clip,(Rect){x,y,dx,dy});
    if(r.dx>0&&r.dy>0)hits[count++]=(Hit){r,id,label,drawing};
}
static int hitAt(int x,int y){
    for(int i=count-1;i>=0;i--)if(contains(hits[i].r,x,y))return i;
    return -1;
}
static void updateControls(void){
    nControls=0;
    for(int i=0;i<count;i++){
        Hit a=hits[i];Rect r=a.r;
        if(!a.label||hitAt(r.x+r.dx/2,r.y+r.dy/2)!=i)continue;
        controls[nControls++]=a;
        if(focusId==a.id){
            rect(r.x,r.y,r.dx,2,0x5da3ff);rect(r.x,r.y+r.dy-2,r.dx,2,0x5da3ff);
            rect(r.x,r.y,2,r.dy,0x5da3ff);rect(r.x+r.dx-2,r.y,2,r.dy,0x5da3ff);
        }
    }
}
EXPORT(items) int items(void){return nControls;}
EXPORT(bounds) Hit *bounds(void){return controls;}
EXPORT(ready) int ready(void){return !booting;}
EXPORT(title) const char* title(void){return booting?T(BRAND,"갈피 OS"):titles[activeDoc()];}
EXPORT(description) const char* description(void){return booting?T(UI,"부팅 중"):body[activeDoc()];}
EXPORT(detail) const char* detail(void){return booting?"":more[activeDoc()];}
EXPORT(address) const char* address(void){int id=activeDoc();return id<5?paths[id]:"";}
static int phone(void){return w<640;}
static int navSplit(int dx){return dx>=638;}
static int paneWidth(int dx){return min(257,max(202,dx*28/100));}
static int showList(int dx){return navSplit(dx)?!collapse:collapse;}
static Rect area(int i){
    if(!offscreen&&i==BOOKS&&(win[i].zoom||phone()))return (Rect){0,PANEL,w,h-PANEL};
    return win[i].frame;
}
static void limit(Rect *r){
    r->x=clamp(r->x,0,w-r->dx);r->y=clamp(r->y,PANEL,h-r->dy);
}
static void arrange(void){
    int aw=min(1010,w-clamp((w-625)/3,26,126)),ah=min(h-PANEL-40,clamp(aw*59/100,480,570));
    if(w>=670&&aw<642)aw=642;
    int y=PANEL+(h-PANEL-ah)*44/100;
    win[BOOKS].frame=(Rect){(w-aw)/2,y,aw,ah};
    int dw=min(w-20,282);
    win[PALETTE].frame=(Rect){phone()?(w-dw)/2:max(18,(w-aw)/2-25),phone()?h-186:y+ah-131,dw,166};
    int bw=min(w-24,424),bh=bw<370?412:365;
    win[BIO].frame=(Rect){(w-bw)/2+min(56,(w-bw)/4),PANEL+(h-PANEL-bh)/2,bw,bh};
    int sw=min(w-20,425),sh=463;
    win[INFO].frame=(Rect){(w-sw)/2,PANEL+(h-PANEL-sh)/2,sw,sh};
    for(int i=0;i<APPS;i++){limit(&win[i].frame);win[i].zoom=0;}
}
static void routeTo(int id){
    if(id==3||id==4)raiseWindow(id==3?BIO:INFO);
    else{
        post=id;
        if(post!=0)win[PALETTE].live=0;
        raiseWindow(BOOKS);
        if(!navSplit(area(BOOKS).dx))collapse=0;
    }
    mode=NORMAL;
}
static void reset(void){
    for(int i=0;i<APPS;i++){order[i]=i;win[i]=(Window){0};}
    post=level=collapse=starOnly=0;focusId=hoverId=-1;moving=-1;
    mode=NORMAL;arrange();raiseWindow(BOOKS);routeTo(initial);lastRoute=activeDoc();
}
static int over(int id){return hoverId==id&&!offscreen;}
static void toolButton(int cx,int cy,int id,int shape,const char *label,int round){
    if(round||over(id))surface(cx-15,cy-15,30,30,round?15:8,over(id)?mix(button,ink,.1f):button);
    symbol(shape,cx,cy,shape==FILLED?0xe99911:ink);
    hit(cx-19,cy-20,38,40,id,label);
}
static void action(int x,int y,int dx,int id,const char *name,int icon){
    surface(x,y,dx,40,10,over(id)?mix(blue,white,.13f):blue);
    int labelX=x+dx/2;
    if(icon>=0){appIcon(icon,x+24,y+20,22);labelX+=13;}
    center(UI,labelX,y+20,name,white);hit(x,y,dx,40,id,name);
}
static void header(int app,Rect r){
    int x=r.x,y=r.y,dx=r.dx,cy=y+HEADER/2;
    hit(x,y,dx,HEADER,DRAG+app,0);
    if(app==BOOKS){
        int split=navSplit(dx)&&showList(dx), left=x+(split?paneWidth(dx):0);
        if(split){
            text(BRAND,x+19,cy,T(BRAND,"글 서랍"),ink);
            toolButton(left-26,cy,FAVORITES,starOnly?FILLED:STAR,T(SM,"별표한 글만 보기"),0);
        }
        toolButton(left+25,cy,NAV,PANE,T(SM,"글 목록 전환"),showList(dx));
        if(!split&&showList(dx)){
            toolButton(left+68,cy,FAVORITES,starOnly?FILLED:STAR,T(SM,"별표한 글만 보기"),0);
        }
        int end=x+dx-24;
        if(!phone()){
            toolButton(end-78,cy,HIDE,MINIMIZE,labelMin[0],1);
            toolButton(end-39,cy,ZOOM,win[0].zoom?RESTORE:MAXIMIZE,win[0].zoom?T(SM,"이전 크기로 복원"):T(SM,"최대화"),1);
        }
        int starX=phone()?end-44:end-123;
        if(post<3&&!(showList(dx)&&!split))
            toolButton(starX,cy,FAVOR,marks&(1<<post)?FILLED:STAR,marks&(1<<post)?T(SM,"별표 해제"):T(SM,"별표 추가"),0);
        const char *name=showList(dx)&&!split?appName[0]:files[post];
        int mx=left+(x+dx-left)/2;
        if(mx+measure(SM,name)/2>starX-24)mx=starX-24-measure(SM,name)/2;
        if(mx-measure(SM,name)/2>left+52)center(SM,mx,cy,name,ink);
    }else{
        appIcon(app,x+27,cy,23);
        center(UI,x+dx/2-9,cy,windowName[app],ink);
        if(dx>344)toolButton(x+dx-63,cy,HIDE+app,MINIMIZE,labelMin[app],1);
    }
    toolButton(x+dx-24,cy,QUIT+app,CLOSE,labelClose[app],1);
    rect(x,y+HEADER-1,dx,1,line);
}


static void listPane(int x,int y,int dx,int dy){
    text(SM,x+18,y+24,starOnly?T(SM,"별표한 글"):T(SM,"최근 글"),muted);
    int ty=y+43;
    for(int i=0;i<3;i++){
        if(starOnly&&!(marks&(1<<i)))continue;
        if(post==i||over(POST+i))surface(x+9,ty,dx-18,69,10,post==i?selectBg:button);
        text(SM,x+20,ty+22,titles[i],ink);
        text(SM,x+20,ty+47,dates[i],post==i?accent:muted);
        if(marks&(1<<i))symbol(FILLED,x+dx-28,ty+47,0xe79e24);
        hit(x+9,ty,dx-18,69,POST+i,titles[i]);ty+=73;
    }
    if(!marks&&starOnly){
        symbol(STAR,x+dx/2,ty+44,muted);
        center(SM,x+dx/2,ty+77,T(SM,"별표한 글이 없습니다"),muted);
        center(SM,x+dx/2,ty+105,T(SM,"전체 글 보기"),accent);
        hit(x+12,ty+84,dx-24,44,EMPTY,T(SM,"전체 글 보기"));
    }
    int bottom=y+dy-62;
    rect(x+16,bottom-4,dx-32,1,line);
    if(over(PROFILE))surface(x+8,bottom,dx-16,54,9,button);
    appIcon(BIO,x+32,bottom+27,28);
    text(UI,x+57,bottom+27,T(UI,"소개"),ink);symbol(FORWARD,x+dx-26,bottom+27,muted);
    hit(x+8,bottom,dx-16,54,PROFILE,appName[BIO]);
}
static void reader(Rect r){
    int y=r.y+HEADER,dy=r.dy-HEADER;
    int nav=showList(r.dx),split=nav&&navSplit(r.dx),left=split?paneWidth(r.dx):0;
    if(nav){
        listPane(r.x,y,split?left:r.dx,dy);
        if(!split)return;
    }
    int gap=clamp((r.dx-left)/15,18,38);
    int inner=min(704,r.dx-left-gap*2);
    int x=r.x+left+(r.dx-left-inner)/2;
    int f=measure(HD,titles[post])<=inner?HD:NARROW;
    int flow=prose(0,0,inner,body[post],0);
    if(*more[post])flow=prose(0,flow+20,inner,more[post],0);
    int picture=post==0?min(inner*AH/AW,dy-190-flow):0;
    int lead=clamp((dy-171-flow-picture)/2,17,48);
    int cy=y+lead+6;
    text(SM,x,cy,meta[post],accent);
    text(f,x,cy+34,titles[post],ink);
    cy+=67;
    if(post==0){
        landscape(x,cy,inner,picture);
        for(int i=0;i<9;i++)for(int j=0;j<9;j++)if(sq(8.5f-i)+sq(8.5f-j)>81){
            rect(x+i,cy+j,1,1,paper);rect(x+inner-i-1,cy+j,1,1,paper);
            rect(x+i,cy+picture-1-j,1,1,paper);rect(x+inner-1-i,cy+picture-1-j,1,1,paper);
        }
        cy+=picture+28;
    }else{rect(x,cy,inner,1,line);cy+=30;}
    cy=prose(x,cy,inner,body[post],1);
    if(*more[post])cy=prose(x,cy+20,inner,more[post],1);
    cy+=10;
    if(post==0){
        action(x,cy,144,TOOL,T(UI,"팔레트 열기"),PALETTE);
        const char *colorNames[]={T(SM,"16색"),T(SM,"8색"),T(SM,"4색")};
        int rx=x+inner-measure(SM,colorNames[level]);
        text(SM,rx,cy+20,colorNames[level],muted);
        for(int i=0;i<4;i++)circle(rx-62+14*i,cy+20,6,colors[map[level][i*4]]);
    }else action(x,cy,119,HOME,T(UI,"첫 글 열기"),-1);
}
static void paletteView(Rect r){
    int x=r.x+16,dx=r.dx-32,y=r.y+HEADER+15,N=16>>level;
    for(int i=0;i<N;i++)
        rect(x+i*dx/N,y,(i+1)*dx/N-i*dx/N,28,colors[map[level][i<<level]]);
    const char *labels[]={T(UI,"16색"),T(UI,"8색"),T(UI,"4색")};
    y+=43;
    surface(x,y,dx,44,12,button);
    for(int i=0;i<3;i++){
        int X=x+i*dx/3,span=(i+1)*dx/3-i*dx/3;
        if(i==level||over(COLOR+i))surface(X+3,y+3,span-6,38,9,i==level?blue:line);
        center(UI,X+span/2,y+22,labels[i],i==level?white:ink);
        hit(X,y,span,44,COLOR+i,labels[i]);
    }
}
static void infoView(Rect r){
    int sys=drawing==INFO,idx=sys?4:3;
    int x=r.x+22,mid=r.x+r.dx/2,dx=r.dx-44,y=r.y+HEADER;
    appIcon(drawing,mid,y+42,52);
    center(BRAND,mid,y+91,sys?T(BRAND,"갈피 OS"):T(BRAND,"안녕하세요"),ink);
    if(sys){
        center(SM,mid,y+117,T(SM,"WebAssembly    ·    0.2"),muted);
        const char *log[]={T(SM,"서버에서 파일 선택"),T(SM,"첫 화면 그리기"),T(SM,"글과 그림 준비"),T(SM,"요청한 문서 열기")};
        surface(x,y+143,dx,163,12,sidebar);
        for(int i=served?0:1;i<4;i++){
            int cy=y+143+(served?21+i*40:30+(i-1)*51);
            text(SM,x+16,cy,log[i],ink);
            if(!i||(stages&(1<<(i-1))))tick(x+dx-23,cy,accent);
        }
        action(mid-70,y+332,140,REBOOT,T(UI,"다시 부팅"),-1);
    }else{
        int cy=prose(x,y+131,dx,body[idx],1);
        prose(x,cy+14,dx,more[idx],1);
    }
}
static void windowView(int app){
    Rect r=area(app);
    int rad=(r.dx==w)?0:14;
    drawing=app;
    if(rad&&!offscreen)shadow(r,rad);
    surface(r.x,r.y,r.dx,r.dy,rad,paper);
    hit(r.x,r.y,r.dx,r.dy,SURFACE+app,0);
    if(app==BOOKS&&showList(r.dx)){
        int dx=navSplit(r.dx)?paneWidth(r.dx):r.dx;
        surface(r.x,r.y,dx,r.dy,rad,sidebar);
        if(dx<r.dx){
            rect(r.x+dx-14,r.y,14,r.dy,sidebar);
            rect(r.x+dx-1,r.y,1,r.dy,line);
        }
    }
    header(app,r);
    if(app==BOOKS)reader(r);
    else if(app==PALETTE)paletteView(r);
    else infoView(r);
}


/* The shell handles app switching, thumbnails, the clock and quick settings. */
static char *digits(char*d,int n,int min2){
    if(n>=10||min2)*d++='0'+n/10;
    *d++='0'+n%10;return d;
}
static char *literal(char *dest,const char *src){while(*src)*dest++=*src++;return dest;}
static void panel(void){
    drawing=SHELL;
    rect(0,0,w,PANEL,0x141418);
    if(over(ACTIVITY)||mode==OVERVIEW||mode==LAUNCHER)surface(5,3,79,32,16,0x39393f);
    surface(16,16,19,6,3,white);circle(42,19,3,0x9f9fa5);
    text(SM,53,19,T(SM,"활동"),white);hit(0,0,89,PANEL,ACTIVITY,T(SM,"활동 개요"));
    char date[64],*d=date;
    if(w>=360){d=digits(d,month,0);d=literal(d,T(SM,"월 "));d=digits(d,today,0);d=literal(d,T(SM,"일   "));}
    d=digits(d,minute/60,1);*d++=':';d=digits(d,minute%60,1);*d=0;
    int width=measure(SM,date)+26;
    if(over(DATE)||mode==CALENDAR)surface((w-width)/2,3,width,32,16,0x39393f);
    center(SM,w/2,19,date,white);
    hit((w-width)/2,0,width,PANEL,DATE,T(SM,"달력"));
    if(over(QUICK)||mode==SETTINGS)surface(w-83,3,78,32,16,0x39393f);
    symbol(dark?MOON:SUN,w-59,19,white);symbol(SLIDERS,w-27,19,white);
    hit(w-88,0,88,PANEL,QUICK,T(SM,"빠른 설정"));
}
static void quickMenu(void){
    int dx=min(306,w-18),x=w-dx-9,y=PANEL+7;
    Rect r={x,y,dx,262};shadow(r,19);surface(x,y,dx,r.dy,19,paper);hit(x,y,dx,r.dy,EMPTY+111,0);
    text(BRAND,x+21,y+30,T(BRAND,"갈피 OS"),ink);
    const int ids[]={THEME,ARRANGE,APP_INFO,REBOOT},shapes[]={MOON,ORGANIZE,INFO,RESTART};
    const char*labels[]={T(UI,"어두운 모드"),T(UI,"창 정돈"),T(UI,"시스템 정보"),T(UI,"다시 부팅")};
    for(int i=0;i<4;i++){
        int cy=y+78+i*50;
        if(over(ids[i]))surface(x+9,cy-23,dx-18,46,12,button);
        if(i==2)appIcon(INFO,x+33,cy,19);else symbol(shapes[i],x+33,cy,ink);
        text(UI,x+59,cy,labels[i],ink);
        if(i==0){surface(x+dx-65,cy-12,44,24,12,dark?blue:0x92929a);
            circle(x+dx-(dark?33:53),cy,9,white);}
        hit(x+9,cy-23,dx-18,46,ids[i],labels[i]);
    }
}
static int weekDay(int yr,int m){
    int t[]={0,3,2,5,0,3,5,1,4,6,2,4};
    yr-=m<3;
    return (yr+yr/4-yr/100+yr/400+t[m-1]+1)%7;
}
static int fileDate(int yr,int m,int day){
    if(yr!=2026)return -1;
    if(m==12&&day==18)return 0;
    if(m==12&&day==7)return 1;
    return (m==11&&day==24)?2:-1;
}
static void calendar(void){
    int mm=year*12+month-1+calOffset,yy=mm/12,m=mm%12+1;
    int days[]={0,31,28,31,30,31,30,31,31,30,31,30,31};
    int countDays=days[m]+(m==2&&yy%4==0&&(yy%100!=0||yy%400==0)),start=weekDay(yy,m);
    int dx=min(330,w-16),x=(w-dx)/2,y=PANEL+7;
    Rect r={x,y,dx,346};shadow(r,18);surface(x,y,dx,r.dy,18,paper);hit(x,y,dx,r.dy,129,0);
    char date[44],*d=digits(date,yy/100,1);d=digits(d,yy%100,1);
    d=literal(d,T(UI,"년 "));d=digits(d,m,0);d=literal(d,T(UI,"월"));*d=0;
    center(UI,w/2,y+29,date,ink);
    toolButton(x+31,y+29,PREV_MONTH,BACK,T(UI,"이전 달"),0);
    toolButton(x+dx-31,y+29,NEXT_MONTH,FORWARD,T(UI,"다음 달"),0);
    const char *week[]={T(SM,"일"),T(SM,"월"),T(SM,"화"),T(SM,"수"),T(SM,"목"),T(SM,"금"),T(SM,"토")};
    int cell=(dx-8)/7,base=(w-6*cell)/2;
    for(int i=0;i<7;i++)center(SM,base+i*cell,y+69,week[i],muted);
    for(int i=1;i<=countDays;i++){
        char n[4];*digits(n,i,0)=0;
        int j=i-1+start,cx=base+(j%7)*cell,cy=y+106+(j/7)*37;
        int isToday=calOffset==0&&i==today,link=fileDate(yy,m,i);
        if(isToday)circle(cx,cy,17,blue);
        if(link>=0){
            if(over(DAYS+link)&&!isToday)circle(cx,cy,17,tint);
            circle(cx,cy+11,2,isToday?white:accent);
            hit(cx-18,cy-18,36,36,DAYS+link,titles[link]);
        }
        center(SM,cx,cy,n,isToday?white:ink);
    }
    circle(w/2-44,y+325,2,accent);
    center(SM,w/2+5,y+325,T(SM,"글을 쓴 날"),muted);
}
static void thumbnail(int app,Rect slot){
    Rect original=win[app].frame,savedClip=clip;
    Rect src=original;src.x=0;src.y=0;
    if(app==BOOKS&&phone()){src.dx=w;src.dy=505;}
    stride=src.dx;offscreen=1;pixels=preview;clip=src;
    win[app].frame=src;
    rect(0,0,src.dx,src.dy,paper);
    windowView(app);
    win[app].frame=original;
    pixels=mainBuffer;stride=w;clip=savedClip;offscreen=0;drawing=SHELL;
    int dx=min(slot.dx,slot.dy*src.dx/src.dy),dy=dx*src.dy/src.dx;
    int x=slot.x+(slot.dx-dx)/2,y=slot.y+(slot.dy-dy)/2;
    if(over(THUMB+app))surface(x-4,y-4,dx+8,dy+8,8,white);
    for(int j=0;j<2*dy;j++){
        u32 *dst=row(2*y+j)+2*x;
        u32 *s=preview+(j*src.dy/dy)*2*src.dx;
        for(int i=0;i<dx*2;i++)dst[i]=s[i*src.dx/dx];
    }
    int cx=slot.x+slot.dx/2;
    appIcon(app,cx,y+dy-1,min(44,slot.dy/4));
    center(SM,cx,y+dy+31,appName[app],white);
    hit(x,y,dx,dy+40,THUMB+app,appName[app]);
}
static void overview(void){
    int step=min(66,(w-34)/5),y=h-62,n=0;
    for(int i=0;i<APPS;i++)n+=win[i].live;
    if(mode==OVERVIEW&&n){
        int cols=n==1?1:2,rows=(n+cols-1)/cols,dx=min(w-22,1050)/cols,dy=(h-169)/rows,j=0;
        for(int i=0;i<APPS;i++){
            int app=order[i];if(!win[app].live)continue;
            int inRow=min(cols,n-(j/cols)*cols);
            Rect tile={(w-dx*inRow)/2+(j%cols)*dx+11,55+dy*(j/cols),dx-22,dy-56};
            thumbnail(app,tile);j++;
        }
    }else{
        int cols=w<650?2:4,dx=min(149,w/cols),rows=4/cols;
        int top=(h-rows*134-45)/2;
        for(int i=0;i<APPS;i++){
            int cx=(w-dx*cols)/2+dx*(i%cols)+dx/2,cy=top+(i/cols)*134+46;
            if(over(THUMB+i))fillRound(cx-59,cy-46,118,119,17,white,38);
            appIcon(i,cx,cy,65);center(UI,cx,cy+57,appName[i],white);
            hit(cx-59,cy-46,118,119,THUMB+i,appName[i]);
        }
    }
    drawing=SHELL;
    int left=(w-step*5)/2;
    fillRound(left-9,y-40,step*5+18,84,24,0x292932,247);
    for(int i=0;i<=APPS;i++){
        int cx=left+step*i+step/2;
        if(over(LAUNCH+i)||(mode==LAUNCHER&&i==APPS))
            surface(cx-step/2+2,y-32,step-4,64,15,0x50505a);
        appIcon(i,cx,y-1,min(45,step-12));
        if(i<APPS&&win[i].live)circle(cx,y+32,3,white);
        hit(cx-step/2,y-36,step,74,LAUNCH+i,i<APPS?labelDash[i]:T(UI,"앱 목록"));
    }
}


static void paint(void){
    count=0;stride=w;pixels=mainBuffer;clip=(Rect){0,0,w,h};drawing=SHELL;
    if(booting){
        rect(0,0,w,h,0x17181c);appIcon(BOOKS,w/2,h/2-28,76);
        center(BRAND,w/2,h/2+43,T(BRAND,"갈피 OS"),white);stages|=1;updateControls();return;
    }
    int overviewOn=mode==OVERVIEW||mode==LAUNCHER;
    wallpaper(overviewOn);
    if(overviewOn)overview();else{
        for(int j=0;j<APPS;j++){
            int app=order[j];
            if(win[app].live&&!win[app].hidden)windowView(app);
        }
        if(mode==CALENDAR||mode==SETTINGS){
            count=0;drawing=SHELL;
            if(mode==CALENDAR)calendar();else quickMenu();
        }
    }
    panel();updateControls();
}
static void configure(int width,int height,int systemNight){
    w=clamp(width,300,MAX_W);
    h=height?clamp(height,phone()?548:546,MAX_H):clamp(w*2/3,594,738);
    night=systemNight;dark=themePref?themePref==2:night;
    theme();prepareBackground();
}
EXPORT(start) void start(int width,int height,int systemNight,int entry){
    configure(width,height,systemNight);stages=0;booting=1;focusId=hoverId=-1;
    served=entry>='0'&&entry<='0'+COUNT(paths);
    initial=served?entry-'0':route();paint();
}
EXPORT(load) void load(void){
    scene();stages|=2;reset();stages|=4;booting=0;paint();
}
EXPORT(size) void resize(int width,int height,int systemNight){
    int oldW=w,oldH=h;configure(width,height,systemNight);
    if(oldW!=w||oldH!=h){arrange();collapse=0;moving=-1;}
    paint();
}
EXPORT(time) int timeChanged(int yr,int mon,int day,int minutes){
    if(year==yr&&month==mon&&today==day&&minute==minutes)return 0;
    year=yr;month=mon;today=day;minute=minutes;
    if(w&&!booting)paint();
    return 1;
}
EXPORT(state) int state(void){
    return post|(level<<3)|(marks<<5)|(themePref<<8)|(collapse<<10)|(starOnly<<11)
       |(win[BOOKS].zoom<<12)|((front()+1)<<13);
}
EXPORT(restore) void restore(int s){
    if(s<0||s>=65536||(s&7)>5||((s>>3)&3)>2||((s>>8)&3)>2||(s>>13)>APPS)return;
    post=s&7;level=(s>>3)&3;marks=(s>>5)&7;themePref=(s>>8)&3;
    collapse=(s>>10)&1;starOnly=(s>>11)&1;win[BOOKS].zoom=(s>>12)&1;
    if((s>>13)>0)raiseWindow((s>>13)-1);
    dark=themePref?themePref==2:night;theme();prepareBackground();paint();
}
EXPORT(focus) void focus(int id){focusId=id;paint();}
EXPORT(navigate) void navigate(void){routeTo(route());focusId=-1;lastRoute=activeDoc();paint();}
static void launch(int app){
    mode=NORMAL;
    if(app==PALETTE){
        if(post!=0)win[PALETTE].frame.y=h-190;
        post=0;
        if(!navSplit(area(BOOKS).dx))collapse=0;
        raiseWindow(BOOKS);
    }
    raiseWindow(app);
}
static int finish(int push){
    int current=activeDoc(),result=1;
    if(current!=lastRoute&&current!=5)result|=push?2:4;
    lastRoute=current;
    paint();
    return result;
}
static int toggleZoom(void){
    if(!phone()){
        int before=navSplit(area(BOOKS).dx);
        win[BOOKS].zoom=!win[BOOKS].zoom;
        if(before!=navSplit(area(BOOKS).dx))collapse=0;
    }
    return finish(0);
}
static int perform(int id,int owner){
    focusId=-1;hoverId=-1;
    if(id==129)return 0;
    if(id==ACTIVITY){mode=mode==OVERVIEW||mode==LAUNCHER?NORMAL:OVERVIEW;}
    else if(id==DATE){mode=mode==CALENDAR?NORMAL:CALENDAR;calOffset=0;}
    else if(id==QUICK)mode=mode==SETTINGS?NORMAL:SETTINGS;
    else if(id==PREV_MONTH||id==NEXT_MONTH)calOffset=clamp(calOffset+(id==NEXT_MONTH?1:-1),-1200,1200);
    else if(id==LAUNCH+APPS)mode=mode==LAUNCHER?OVERVIEW:LAUNCHER;
    else if(id>=LAUNCH&&id<LAUNCH+APPS)launch(id-LAUNCH);
    else if(id>=THUMB&&id<THUMB+APPS)launch(id-THUMB);
    else if(id==THEME){dark=!dark;themePref=dark?2:1;theme();prepareBackground();}
    else if(id==REBOOT){initial=0;booting=1;stages=0;lastRoute=0;post=0;reset();paint();return 5;}
    else{
        mode=NORMAL;
        if(owner>=0)raiseWindow(owner);
        if(id==ARRANGE){arrange();collapse=0;raiseWindow(BOOKS);}
        else if(id==APP_INFO)launch(INFO);
        else if(id==PROFILE)launch(BIO);
        else if(id>=POST&&id<POST+3)routeTo(id-POST);
        else if(id>=DAYS&&id<DAYS+3)routeTo(id-DAYS);
        else if(id==HOME)routeTo(0);
        else if(id==NAV)collapse=!collapse;
        else if(id==FAVORITES)starOnly=!starOnly;
        else if(id==FAVOR&&post<3)marks^=1<<post;
        else if(id==EMPTY)starOnly=0;
        else if(id==TOOL)launch(PALETTE);
        else if(id>=COLOR&&id<COLOR+3)level=id-COLOR;
        else if(id>=HIDE&&id<HIDE+APPS)win[id-HIDE].hidden=1;
        else if(id>=QUIT&&id<QUIT+APPS){
            int i=id-QUIT;
            win[i].live=0;win[i].zoom=0;
            if(i==BOOKS)win[PALETTE].live=0;
        }else if(id==ZOOM)return toggleZoom();
    }
    if(front()==-1&&mode==NORMAL)mode=OVERVIEW;
    return finish(id<QUIT&&!(id>=HIDE&&id<HIDE+APPS));
}
EXPORT(input) int input(int x,int y){
    if(booting)return 0;
    int index=hitAt(x,y);
    if(index<0){mode=front()<0?OVERVIEW:NORMAL;return finish(0);}
    return perform(hits[index].id,hits[index].owner);
}
EXPORT(escape) int escape(void){
    if(mode!=NORMAL){mode=front()<0?OVERVIEW:NORMAL;return finish(0);}
    if(front()>0)return perform(QUIT+front(),front());
    if(collapse&& !navSplit(area(BOOKS).dx))return perform(NAV,BOOKS);
    return 0;
}
EXPORT(moving) int isMoving(void){return moving>=0;}
EXPORT(begin) int begin(int x,int y,int time){
    if(booting)return 0;
    int index=hitAt(x,y);if(index<0)return 0;
    int id=hits[index].id;if(id<DRAG||id>=DRAG+APPS)return 0;
    moving=id-DRAG;origin=win[moving].frame;startX=x;startY=y;startTime=time;
    dragged=0;focusId=-1;raiseWindow(moving);paint();return 1;
}
EXPORT(move) int move(int x,int y){
    if(booting)return 0;
    if(moving<0){
        int i=hitAt(x,y),id=(i>=0&&hits[i].label)?hits[i].id:-1;
        if(id==hoverId)return 0;
        hoverId=id;paint();return 1;
    }
    if(!dragged&&dist(x-startX)+dist(y-startY)<4)return 0;
    dragged=1;
    if(moving==BOOKS&&phone())return 0;
    if(win[moving].zoom){win[moving].zoom=0;origin.x=startX-origin.dx/2;origin.y=PANEL;}
    Rect *r=&win[moving].frame;r->x=origin.x+x-startX;r->y=origin.y+y-startY;
    limit(r);paint();return 1;
}
EXPORT(end) int end(int x,int y,int time){
    if(moving<0)return 0;
    int app=moving;move(x,y);moving=-1;
    if(!dragged&&app==BOOKS&&lastClick==app&&(unsigned)(time-lastTime)<420){
        lastClick=-1;return toggleZoom();
    }
    lastClick=dragged?-1:app;lastTime=startTime;
    if(dragged&&app==BOOKS&&y<=PANEL+2&&!phone()){win[app].frame=origin;win[app].zoom=1;}
    return finish(0);
}
EXPORT(cancel) void cancel(void){if(moving>=0)win[moving].frame=origin;moving=-1;paint();}
EXPORT(grip) int grip(int x,int y){
    int n=hitAt(x,y);if(n<0)return 0;
    int id=hits[n].id;return id>=DRAG&&id<DRAG+APPS&&!(id==DRAG&&phone());
}

