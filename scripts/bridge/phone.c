// Test-only symbols. Reuse real libmtp allocation, metadata destructors,
// error stack and type checking. Stand in for the operations that touch USB.
#include <assert.h>
#include <unistd.h>
static Phone bridge;
static LIBMTP_devicestorage_t testvol = {
 .id=0x10001, .StorageDescription="Shared storage",.MaxCapacity=20000000,.FreeSpaceInBytes=15000000
};
static uint8_t saved[1500000];
static size_t received_size=0;
static char file_name[1024];

LIBMTP_error_number_t LIBMTP_Detect_Raw_Devices(LIBMTP_raw_device_t **devices,int *count){
    *count=1;
    *devices=calloc(1,sizeof(LIBMTP_raw_device_t));
    return LIBMTP_ERROR_NONE;
}
Phone *LIBMTP_Open_Raw_Device_Uncached(LIBMTP_raw_device_t *raw){
    assert(raw!=NULL);
    return &bridge;
}
void LIBMTP_Release_Device(Phone *p){assert(p==&bridge);}
char *LIBMTP_Get_Friendlyname(Phone *p){assert(p==&bridge);return strdup("Bridge test");}
int LIBMTP_Get_Storage(Phone *p,int const sortby){
    assert(sortby==0);
    p->storage=&testvol;
    return 0;
}
uint32_t LIBMTP_Create_Folder(Phone *p,char *name,uint32_t parent,uint32_t storage){
    assert(p==&bridge && storage==testvol.id && parent==LIBMTP_FILES_AND_FOLDERS_ROOT);
    assert(!strcmp(name,"Test")); return 77;
}
int LIBMTP_Get_Children(Phone *p,uint32_t const volume,uint32_t const parent,uint32_t **out){
    assert(p==&bridge && volume==testvol.id);
    if(parent==77&&!received_size)return 0;
    *out=calloc(1,sizeof(uint32_t));
    **out=parent==LIBMTP_FILES_AND_FOLDERS_ROOT?77:90;return 1;
}
LIBMTP_file_t *LIBMTP_Get_Filemetadata(Phone *p,uint32_t const id){
    assert(p==&bridge && (id==77||id==90));
    LIBMTP_file_t *f=LIBMTP_new_file_t();
    f->item_id=id;f->storage_id=testvol.id;f->filename=strdup(id==77?"Test":file_name);
    f->filetype=id==77?LIBMTP_FILETYPE_FOLDER:LIBMTP_FILETYPE_PNG;
    f->filesize=id==77?0:received_size;
    return f;
}
int LIBMTP_Send_File_From_File_Descriptor(Phone *p,int const fd,LIBMTP_file_t *const f,LIBMTP_progressfunc_t const cb,void const *const ctx){
    assert(p==&bridge&&f->storage_id==testvol.id&&f->parent_id==77);
    assert(f->filetype==LIBMTP_FILETYPE_PNG&&f->filesize==1333333);
    strlcpy(file_name,f->filename,sizeof file_name);
    while(received_size<f->filesize){
        ssize_t n=read(fd,saved+received_size,65536);assert(n>0);received_size+=n;
        if(cb(received_size,f->filesize,ctx))return -1;
    }
    return 0;
}
int LIBMTP_Get_File_To_File_Descriptor(Phone *p,uint32_t const id,int const fd,LIBMTP_progressfunc_t const cb,void const * const ctx){
    assert(p==&bridge&&id==90);
    size_t progress=0;
    while(progress<received_size){
        size_t chunk=received_size-progress;
        if(chunk>8192)chunk=8192;
        ssize_t n=write(fd,saved+progress,chunk);assert(n>0);progress+=n;
        if(cb(progress,received_size,ctx))return -1;
    }
    return 0;
}
