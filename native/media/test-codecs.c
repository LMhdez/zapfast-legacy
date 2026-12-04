#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <sys/stat.h>
extern int zfl_webp_first_rgba(const uint8_t*,size_t,uint8_t**,int*,int*);
extern void zfl_codec_free(void*);
extern int zfl_opus_to_wav(const char*,const char*);
extern void *zfl_webp_animation_open(const uint8_t*,size_t,int*,int*);
extern int zfl_webp_animation_next(void*,uint8_t**,int*);
extern void zfl_webp_animation_close(void*);
static uint32_t le32(const uint8_t *p){
    return (uint32_t)p[0]|((uint32_t)p[1]<<8)|((uint32_t)p[2]<<16)|((uint32_t)p[3]<<24);
}
int main(int argc,char **argv){
    assert(argc==5);
    FILE *f=fopen(argv[1],"rb");assert(f);
    uint8_t data[65536],*rgba=NULL;
    size_t n=fread(data,1,sizeof(data),f);assert(feof(f));fclose(f);
    int w=0,h=0;
    assert(zfl_webp_first_rgba(data,n,&rgba,&w,&h));
    assert(w==16&&h==16&&rgba&&rgba[0]>200&&rgba[1]<40&&rgba[2]<40&&rgba[3]==255);
    zfl_codec_free(rgba);rgba=NULL;
    assert(!zfl_webp_first_rgba(data,8,&rgba,&w,&h)&&!rgba);
    assert(zfl_opus_to_wav(argv[2],argv[3]));
    struct stat s;assert(!stat(argv[3],&s));
    f=fopen(argv[3],"rb");assert(f);
    uint8_t header[44];assert(fread(header,1,44,f)==44);fclose(f);
    assert(!memcmp(header,"RIFF",4)&&!memcmp(header+8,"WAVEfmt ",8)&&!memcmp(header+36,"data",4));
    assert(le32(header+24)==48000&&le32(header+40)==19200&&s.st_size==19244);
    assert(!zfl_opus_to_wav(argv[2],argv[3]));
    assert(!zfl_opus_to_wav(argv[1],argv[3]));
    assert(!stat(argv[3],&s)&&s.st_size==19244);
    f=fopen(argv[4],"rb");assert(f);
    n=fread(data,1,sizeof(data),f);assert(feof(f));fclose(f);
    void *anim=zfl_webp_animation_open(data,n,&w,&h);
    assert(anim&&w==16&&h==16);
    int delay=0;
    for(int i=0;i<5;i++){
        assert(zfl_webp_animation_next(anim,&rgba,&delay)&&rgba&&delay>=50&&delay<=10000);
        if(i%2==0)assert(rgba[0]>200&&rgba[2]<40);
        else assert(rgba[0]<40&&rgba[2]>200);
        zfl_codec_free(rgba);rgba=NULL;
    }
    zfl_webp_animation_close(anim);
    assert(!zfl_webp_animation_open(data,8,&w,&h));
    puts("PASS: WebP RGBA, animation frame order/loop, Ogg/Opus PCM, malformed input, exclusive WAV output");
    return 0;
}
