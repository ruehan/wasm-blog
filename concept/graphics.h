/* Geometry is in logical pixels. The output surface uses two samples per axis. */
static float sq(float v){return v*v;}
static float root(float x){return __builtin_sqrtf(x);}
static int lerp(int a,int b,float t){return a+(int)((b-a)*t);}
static u32 mix(u32 a,u32 b,float t){
    if(t<=0)return a;
    if(t>=1)return b;
    return (lerp(a>>16,b>>16,t)<<16)|(lerp((a>>8)&255,(b>>8)&255,t)<<8)|lerp(a&255,b&255,t);
}
static u32 *row(int y){return pixels+2*stride*y;}
static void fillRound(int x,int y,int dx,int dy,int rad,u32 color,int alpha){
    int r=min(min(rad*2,dy),dx);
    int top=max(clip.y,y)*2, end=min(y+dy,clip.y+clip.dy)*2;
    u32 value=rgb(color);
    for(int j=top;j<end;j++){
        int d=r-min(j-2*y,2*(y+dy)-1-j),pad=d>0?r-(int)(root(r*r-sq(d-.5f))+.5f):0;
        int a=max(clip.x*2,2*x+pad),b=min(2*(clip.x+clip.dx),2*(x+dx)-pad);
        u32 *dest=row(j);
        if(alpha>=256){for(int i=a;i<b;i++)dest[i]=value;}
        else{for(int i=a;i<b;i++)dest[i]=blend(dest[i],value,alpha);}
    }
}
static void surface(int x,int y,int dx,int dy,int r,u32 c){fillRound(x,y,dx,dy,r,c,256);}
static void circle(int x,int y,int r,u32 c){surface(x-r,y-r,2*r,2*r,r,c);}
static void shadow(Rect r,int radius){
    for(int d=22;d>=2;d-=2)
        fillRound(r.x-d,r.y-d/2,r.dx+2*d,r.dy+2*d,radius+d,0x0b1025,d<6?19:7);
    fillRound(r.x-1,r.y-1,r.dx+2,r.dy+2,radius+1,0x050712,64);
}
static void stroke(float x1,float y1,float x2,float y2,float weight,u32 c){
    float ax=x2-x1,ay=y2-y1,den=ax*ax+ay*ay;
    if(den<.0001f)den=1;
    int padding=(int)weight+2;
    int left=max(clip.x,min((int)x1,(int)x2)-padding)*2;
    int right=min(clip.x+clip.dx,max((int)x1,(int)x2)+padding)*2;
    int top=max(clip.y,min((int)y1,(int)y2)-padding)*2;
    int bottom=min(clip.y+clip.dy,max((int)y1,(int)y2)+padding)*2;
    for(int j=top;j<bottom;j++)for(int i=left;i<right;i++){
        float x=i*.5f+.25f-x1,y=j*.5f+.25f-y1,t=(x*ax+y*ay)/den;
        t=t<0?0:t>1?1:t;
        int a=(int)((weight*.5f+.25f-root(sq(x-ax*t)+sq(y-ay*t)))*512);
        if(a>0){u32*p=row(j)+i;*p=blend(*p,rgb(c),min(a,256));}
    }
}
static void tick(int x,int y,u32 color){
    stroke(x-5,y,x-2,y+3,2,color);stroke(x-2,y+3,x+5,y-4,2,color);
}
enum { BOOKS, PALETTE, BIO, INFO, APPS };
enum { CLOSE=10, MAXIMIZE, RESTORE, MINIMIZE, PANE, STAR, FILLED, SLIDERS, MOON, SUN, GRID, RESTART, BACK, FORWARD, CHECK, ORGANIZE, CLOCK };
static void symbol(int kind,int x,int y,u32 c){
    switch(kind){
    case CLOSE:stroke(x-4,y-4,x+4,y+4,1.7f,c);stroke(x+4,y-4,x-4,y+4,1.7f,c);break;
    case RESTORE:
    case MAXIMIZE:
        if(kind==RESTORE){rect(x-3,y-6,9,2,c);rect(x+4,y-6,2,9,c);x--;y++;}
        for(int k=-1;k<=1;k+=2){rect(x-5,y+k*4-1,10,2,c);rect(x+k*4-1,y-5,2,10,c);}break;
    case MINIMIZE:rect(x-5,y+3,10,2,c);break;
    case PANE:
        for(int k=-1;k<=1;k+=2){rect(x-9,y+6*k-1,18,2,c);rect(x+8*k-1,y-7,2,14,c);}
        rect(x-3,y-6,2,12,c);break;
    case FILLED:
    case STAR:{
        const int p[][2]={{0,-8},{2,-3},{8,-2},{4,2},{5,8},{0,5},{-5,8},{-4,2},{-8,-2},{-2,-3},{0,-8}};
        for(int i=0;i<10;i++)stroke(x+p[i][0],y+p[i][1],x+p[i+1][0],y+p[i+1][1],1.6f,c);
        if(kind==FILLED){circle(x,y,5,c);rect(x-4,y+3,8,3,c);}
        break;}
    case SLIDERS:
        for(int i=-1;i<=1;i+=2){surface(x-9,y+i*4-1,18,2,1,c);circle(x+3*i,y+4*i,3,c);}
        break;
    case SUN:
        circle(x,y,4,c);for(int i=-1;i<2;i++)for(int j=-1;j<2;j++)if(i||j){
            int a=i&&j?5:7;
            stroke(x+i*a,y+j*a,x+i*(a+1),y+j*(a+1),1.7f,c);}
        break;
    case MOON:for(int i=-8;i<=8;i++)for(int j=-8;j<=8;j++)
        if(i*i+j*j<=62&&(i-4)*(i-4)+(j+4)*(j+4)>48)rect(x+i,y+j,1,1,c);
        break;
    case GRID:for(int i=-1;i<2;i++)for(int j=-1;j<2;j++)circle(x+i*7,y+j*7,2,c);break;
    case RESTART:for(int i=-8;i<=8;i++)for(int j=-8;j<=8;j++)
        if(i*i+j*j<=65&&i*i+j*j>37&&(i>0||j>=0||j<=-5))rect(x+i,y+j,1,1,c);
        stroke(x-8,y-7,x-8,y-2,1.8f,c);stroke(x-8,y-2,x-3,y-2,1.8f,c);break;
    case BACK:case FORWARD:{int n=kind==BACK?-1:1;
        stroke(x-2*n,y-5,x+3*n,y,2,c);stroke(x-2*n,y+5,x+3*n,y,2,c);break;}
    case CHECK:tick(x,y,c);break;
    case ORGANIZE:for(int i=-1;i<2;i+=2)for(int j=-1;j<2;j+=2)surface(x+5*i-4,y+4*j-3,8,6,2,c);break;
    case CLOCK:circle(x,y,8,c);circle(x,y,6,paper);rect(x-1,y-4,2,5,c);rect(x,y-1,4,2,c);break;
    }
}
static void appIcon(int app,int x,int y,int s){
    int m=s/2,X=x-m,Y=y-m;
    if(app==BOOKS){
        surface(X,Y+s/8,4*s/9,s/3,s/10,0x2468b4);
        surface(X,Y+s/5,s,7*s/10,s/9,0x2365ad);
        surface(X+s/12,Y+3*s/10,s-2*(s/12),s/3,s/16,0xe0f3ff);
        surface(X,Y+3*s/8,s,9*s/16,s/9,0x2882dc);
        surface(X,Y+3*s/8,s,9*s/16-2,s/9,0x65b7f9);
        if(s>30){surface(x-s/8,y+s/12,s/4,3,2,0xe5f6ff);}
    }else if(app==PALETTE){
        surface(X,Y,s,s,s/4,0x6c48c6);
        surface(X,Y,s,s-2,s/4,0x945dec);
        circle(x-s/7,y-s/7,s/6,0xff9b81);circle(x+s/7,y-s/7,s/6,0xffdc65);
        circle(x-s/7,y+s/7,s/6,0x58dbb0);circle(x+s/7,y+s/7,s/6,0x72cfff);
    }else if(app==BIO){
        surface(X,Y,s,s,s/4,0x15785f);surface(X,Y,s,s-2,s/4,0x2db693);
        circle(x,y-s/7,s/5,0xf5ffff);
        surface(x-s/4,y+s/12,s/2,s/4,s/8,0xf5ffff);
    }else if(app==INFO){
        circle(x,y,m,0x2454bc);circle(x,y-1,m-1,0x4a8cf2);
        int d=max(2,s/9);
        circle(x,y-s/5,d/2,white);surface(x-d/2,y-s/20,d,s/3,1,white);
    }else symbol(GRID,x,y,white);
}

/* A continuous, layered abstract wallpaper, independent of the article image. */
static u32 backdrop[MAX_W*MAX_H];
static void prepareBackground(void){
    for(int i=0;i<w;i++){
        float u=(float)i/w;
        float fold=.08f+.78f*sq(1-u),ridge=.92f-.61f*u+.10f*sq(u);
        for(int j=0;j<h;j++){
            float v=(float)j/h;
            float d=v-fold;
            u32 c=mix(0x1649a4,0x4dbce1,.24f+.94f*u-.4f*v);
            c=mix(c,0x0d306d,.3f+v*.8f-u*.7f);
            if(d>-.33f)c=mix(c,0x38cbcb,(d+.33f)*1.6f*u);
            if(d>0)c=mix(mix(0x204dc7,0x1288dc,u),0x57d7e7,d*2.1f+u*.3f);
            float d2=v-ridge;
            if(d2>0)c=mix(mix(0x172664,0x5a52da,u*u),0x4593fb,d2*2.2f);
            float d3=v-.57f-.45f*u+.23f*sq(u);
            if(d3>0)c=mix(mix(0x5948c8,0x9074f6,u),0x282581,d3*2.3f);
            float d4=v-.78f-.38f*sq(1-u)+.12f*u;
            if(d4>0)c=mix(0x1b328f,0x3b68dc,2.7f*d4);
            if(dark)c=mix(c,0x09122f,.57f);
            backdrop[j*w+i]=rgb(c);
        }
    }
}
static void wallpaper(int dim){
    for(int y=0;y<h;y++){
        u32 *a=row(y*2),*b=a+2*w;
        for(int x=0;x<w;x++){
            u32 c=backdrop[y*w+x];
            if(dim)c=blend(c,rgb(0x15151d),160);
            a[x*2]=a[x*2+1]=b[x*2]=b[x*2+1]=c;
        }
    }
}
