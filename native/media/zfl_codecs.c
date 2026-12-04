#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <fcntl.h>
#include <unistd.h>
#include <sys/stat.h>
#include <webp/demux.h>
#include <opus/opus.h>
#include <opus/opusfile.h>

// Input is an authenticated downloaded attachment in a private directory.
// Output uses straight RGBA; caller frees with zfl_codec_free.
void zfl_codec_free(void *p){free(p);}
int zfl_webp_first_rgba(const uint8_t *bytes,size_t n,uint8_t **out,int *w,int *h){
    if(!bytes||!out||!w||!h||!n||n>4u*1024u*1024u)return 0;
    *out=NULL;*w=0;*h=0;
    WebPBitstreamFeatures f;
    if(WebPGetFeatures(bytes,n,&f)!=VP8_STATUS_OK||f.width<1||f.height<1||
       f.width>2048||f.height>2048||(uint64_t)f.width*f.height>1024u*1024u)return 0;
    WebPData data={bytes,n};
    WebPAnimDecoderOptions options;
    if(!WebPAnimDecoderOptionsInit(&options))return 0;
    options.color_mode=MODE_RGBA;options.use_threads=0;
    WebPAnimDecoder *decoder=WebPAnimDecoderNew(&data,&options);
    if(!decoder)return 0;
    WebPAnimInfo info;
    uint8_t *frame=NULL;int stamp=0,ok=0;
    if(WebPAnimDecoderGetInfo(decoder,&info)&&info.canvas_width==(uint32_t)f.width&&
       info.canvas_height==(uint32_t)f.height&&WebPAnimDecoderGetNext(decoder,&frame,&stamp)&&frame){
        size_t size=(size_t)f.width*f.height*4;
        uint8_t *copy=malloc(size);
        if(copy){memcpy(copy,frame,size);*out=copy;*w=f.width;*h=f.height;ok=1;}
    }
    WebPAnimDecoderDelete(decoder);
    return ok;
}
static void le16(uint8_t *p,uint16_t v){p[0]=(uint8_t)v;p[1]=(uint8_t)(v>>8);}
static void le32(uint8_t *p,uint32_t v){le16(p,(uint16_t)v);le16(p+2,(uint16_t)(v>>16));}
static int wav_header(FILE *file,uint32_t bytes,unsigned channels){
    uint8_t h[44]={0};
    memcpy(h,"RIFF",4);le32(h+4,36+bytes);memcpy(h+8,"WAVEfmt ",8);
    le32(h+16,16);le16(h+20,1);le16(h+22,channels);le32(h+24,48000);
    le32(h+28,48000*channels*2);le16(h+32,channels*2);le16(h+34,16);
    memcpy(h+36,"data",4);le32(h+40,bytes);
    return fseek(file,0,SEEK_SET)==0&&fwrite(h,1,sizeof(h),file)==sizeof(h);
}
// Decode 10 minutes maximum, mono/stereo, 48 kHz PCM. No whole-file PCM buffer.
// Reject chained streams and partial/corrupt output. Never overwrite a file.
int zfl_opus_to_wav(const char *input,const char *output){
    if(!input||!output)return 0;
    struct stat s;
    if(lstat(input,&s)||!S_ISREG(s.st_mode)||s.st_size<=0||s.st_size>32*1024*1024)return 0;
    int err=0;OggOpusFile *of=op_open_file(input,&err);
    if(!of)return 0;
    const OpusHead *head=op_head(of,0);
    int channels=head?head->channel_count:0;
    ogg_int64_t total=op_pcm_total(of,-1);
    if(op_link_count(of)!=1||(channels!=1&&channels!=2)||total<=0||total>48000LL*600){
        op_free(of);return 0;
    }
    int fd=open(output,O_WRONLY|O_CREAT|O_EXCL|O_NOFOLLOW,0600);
    if(fd<0){op_free(of);return 0;}
    FILE *f=fdopen(fd,"wb");
    if(!f){close(fd);unlink(output);op_free(of);return 0;}
    opus_int16 pcm[4096];uint8_t encoded[sizeof(pcm)];
    uint64_t frames=0;int ok=wav_header(f,0,(unsigned)channels);
    while(ok){
        int li=-1,n=op_read(of,pcm,4096,&li);
        if(n==0)break;
        if(n<0||li!=0||n>4096/channels||frames+(uint64_t)n>(uint64_t)total){ok=0;break;}
        size_t samples=(size_t)n*channels;
        for(size_t i=0;i<samples;i++)le16(encoded+2*i,(uint16_t)pcm[i]);
        if(fwrite(encoded,2,samples,f)!=samples){ok=0;break;}
        frames+=(uint64_t)n;
    }
    if(frames!=(uint64_t)total)ok=0;
    if(ok)ok=wav_header(f,(uint32_t)(frames*channels*2),(unsigned)channels)&&fflush(f)==0;
    if(fclose(f)!=0)ok=0;
    op_free(of);
    if(!ok)unlink(output);
    return ok;
}


// Keep one decoder and at most one copied frame outside it. The caller
// retains the immutable compressed data until close. Timestamps are cumulative.
typedef struct {
    WebPAnimDecoder *decoder;
    int width,height;
    int previous;
} ZFLWebPAnimation;

void *zfl_webp_animation_open(const uint8_t *bytes,size_t n,int *w,int *h){
    if(!bytes||!w||!h||!n||n>4u*1024u*1024u)return NULL;
    WebPBitstreamFeatures f;
    if(WebPGetFeatures(bytes,n,&f)!=VP8_STATUS_OK||!f.has_animation||
       f.width<1||f.height<1||f.width>1024||f.height>1024||
       (uint64_t)f.width*f.height>1024u*1024u)return NULL;
    WebPData data={bytes,n};
    WebPAnimDecoderOptions options;
    if(!WebPAnimDecoderOptionsInit(&options))return NULL;
    options.color_mode=MODE_RGBA;options.use_threads=0;
    WebPAnimDecoder *decoder=WebPAnimDecoderNew(&data,&options);
    if(!decoder)return NULL;
    WebPAnimInfo info;
    if(!WebPAnimDecoderGetInfo(decoder,&info)||info.canvas_width!=(uint32_t)f.width||
       info.canvas_height!=(uint32_t)f.height||info.frame_count<2||info.frame_count>300){
        WebPAnimDecoderDelete(decoder);return NULL;
    }
    ZFLWebPAnimation *a=calloc(1,sizeof(*a));
    if(!a){WebPAnimDecoderDelete(decoder);return NULL;}
    a->decoder=decoder;a->width=f.width;a->height=f.height;
    *w=f.width;*h=f.height;return a;
}
int zfl_webp_animation_next(void *handle,uint8_t **out,int *delay_ms){
    ZFLWebPAnimation *a=handle;
    if(!a||!out||!delay_ms)return 0;
    *out=NULL;*delay_ms=0;
    if(!WebPAnimDecoderHasMoreFrames(a->decoder)){
        WebPAnimDecoderReset(a->decoder);a->previous=0;
    }
    uint8_t *frame=NULL;int stamp=0;
    if(!WebPAnimDecoderGetNext(a->decoder,&frame,&stamp)||!frame||stamp<a->previous)return 0;
    int delta=stamp-a->previous;a->previous=stamp;
    size_t size=(size_t)a->width*a->height*4;
    uint8_t *copy=malloc(size);
    if(!copy)return 0;
    memcpy(copy,frame,size);*out=copy;
    // Keep decode/display work bounded on old hardware.
    *delay_ms=delta<50?50:(delta>10000?10000:delta);
    return 1;
}
void zfl_webp_animation_close(void *handle){
    ZFLWebPAnimation *a=handle;
    if(a){WebPAnimDecoderDelete(a->decoder);free(a);}
}

void *zfl_voip_opus_encoder_create(int sample_rate,int channels){
    if((sample_rate!=16000&&sample_rate!=48000)||(channels!=1&&channels!=2))return NULL;
    int err=0;
    OpusEncoder *enc=opus_encoder_create((opus_int32)sample_rate,channels,OPUS_APPLICATION_VOIP,&err);
    if(!enc||err!=OPUS_OK)return NULL;
    opus_encoder_ctl(enc,OPUS_SET_BITRATE(24000));
    opus_encoder_ctl(enc,OPUS_SET_COMPLEXITY(5));
    return enc;
}

int32_t zfl_voip_opus_encode(void *enc,const int16_t *pcm,int frame_samples,uint8_t *out,int32_t max_bytes){
    if(!enc||!pcm||!out||frame_samples<=0||frame_samples>2880||max_bytes<=0||max_bytes>4096)return -1;
    opus_int32 n=opus_encode((OpusEncoder*)enc,(const opus_int16*)pcm,frame_samples,(unsigned char*)out,(opus_int32)max_bytes);
    return (n>0)?(int32_t)n:-1;
}

void *zfl_voip_opus_decoder_create(int sample_rate,int channels){
    if((sample_rate!=16000&&sample_rate!=48000)||(channels!=1&&channels!=2))return NULL;
    int err=0;
    OpusDecoder *dec=opus_decoder_create((opus_int32)sample_rate,channels,&err);
    if(!dec||err!=OPUS_OK)return NULL;
    return dec;
}

int32_t zfl_voip_opus_decode(void *dec,const uint8_t *packet,int32_t len,int16_t *pcm_out,int max_frame_samples){
    if(!dec||!pcm_out||max_frame_samples<=0||max_frame_samples>2880)return -1;
    if((!packet&&len!=0)||len<0||len>4096)return -1;
    int n=opus_decode((OpusDecoder*)dec,(const unsigned char*)packet,(opus_int32)len,(opus_int16*)pcm_out,max_frame_samples,0);
    return (n>0)?(int32_t)n:-1;
}

void zfl_voip_opus_destroy(void *enc,void *dec){
    if(enc)opus_encoder_destroy((OpusEncoder*)enc);
    if(dec)opus_decoder_destroy((OpusDecoder*)dec);
}

