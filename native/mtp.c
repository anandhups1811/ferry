// Use the installed libmtp headers here so Rust never assumes C structure layouts.
#include <libmtp.h>
#include <stdlib.h>
#include <string.h>

typedef LIBMTP_mtpdevice_t Phone;
typedef void (*Volume)(void*,uint32_t,const char*,uint64_t,uint64_t,int);
typedef void (*Entry)(void*,uint32_t,const char*,uint64_t,int64_t,int);

Phone *mtp_open(int *status) {
    LIBMTP_raw_device_t *devices = NULL;
    int count = 0;
    LIBMTP_error_number_t rc = LIBMTP_Detect_Raw_Devices(&devices,&count);
    Phone *phone = NULL;
    if (rc == LIBMTP_ERROR_NO_DEVICE_ATTACHED || (rc == LIBMTP_ERROR_NONE && !count)) *status = 0;
    else if (rc != LIBMTP_ERROR_NONE) *status = -1;
    else if (count > 1) *status = 2;
    else {
        phone = LIBMTP_Open_Raw_Device_Uncached(devices);
        *status = 1;
    }
    free(devices);
    return phone;
}

int mtp_volumes(Phone *p, Volume cb, void *ctx) {
    LIBMTP_Clear_Errorstack(p);
    if (LIBMTP_Get_Storage(p,LIBMTP_STORAGE_SORTBY_NOTSORTED) < 0) return -1;
    for (LIBMTP_devicestorage_t *s = p->storage; s; s = s->next)
        cb(ctx,s->id,s->StorageDescription,s->MaxCapacity,s->FreeSpaceInBytes,s->AccessCapability != 0);
    return 0;
}

// The convenience listing API can silently skip a failed metadata read.
// Enumerate handles first so an incomplete directory never counts as a copy.
extern _Bool ferry_cancel_requested(void);
int mtp_list(Phone *p, uint32_t storage, uint32_t parent, Entry cb, void *ctx) {
    LIBMTP_Clear_Errorstack(p);
    uint32_t *ids = NULL;
    int count = LIBMTP_Get_Children(p, storage, parent, &ids);
    if (count < 0) return -1;
    int result = 0;
    for (int i = 0; i < count; ++i) {
        if (ferry_cancel_requested()) { result = -1; break; }
        LIBMTP_file_t *f = LIBMTP_Get_Filemetadata(p, ids[i]);
        if (!f || !f->filename) {
            if (f) LIBMTP_destroy_file_t(f);
            result = -1;
            break;
        }
        cb(ctx,f->item_id,f->filename,f->filesize,f->modificationdate,f->filetype == LIBMTP_FILETYPE_FOLDER);
        LIBMTP_destroy_file_t(f);
    }
    LIBMTP_FreeMemory(ids);
    return result;
}

static LIBMTP_filetype_t file_type(const char *name) {
    const char *ext = strrchr(name,'.');
    if (ext) {
        #define TYPE(str, type) if (!strcasecmp(ext+1, str)) return LIBMTP_FILETYPE_##type;
        TYPE("jpg",JPEG) TYPE("jpeg",JPEG) TYPE("png",PNG) TYPE("gif",GIF)
        TYPE("mp4",MP4) TYPE("mov",QT) TYPE("mp3",MP3) TYPE("wav",WAV)
        TYPE("m4a",M4A) TYPE("flac",FLAC) TYPE("ogg",OGG) TYPE("txt",TEXT)
        #undef TYPE
    }
    return LIBMTP_FILETYPE_UNKNOWN;
}

int mtp_put(Phone *p, uint32_t storage, uint32_t parent, const char *name, int fd,
            uint64_t size, int64_t mtime, LIBMTP_progressfunc_t cb, const void *ctx) {
    LIBMTP_Clear_Errorstack(p);
    LIBMTP_file_t *f = LIBMTP_new_file_t();
    if (!f) return -1;
    f->filename = strdup(name);
    if (!f->filename) { LIBMTP_destroy_file_t(f); return -1; }
    f->filetype = file_type(name);
    f->filesize = size;
    f->modificationdate = mtime;
    f->storage_id = storage;
    f->parent_id = parent;
    int rc = LIBMTP_Send_File_From_File_Descriptor(p,fd,f,cb,ctx);
    LIBMTP_destroy_file_t(f);
    return rc;
}

const char *mtp_error(Phone *p) {
    LIBMTP_error_t *e = LIBMTP_Get_Errorstack(p);
    return e ? e->error_text : NULL;
}
