idf_component_register(SRCS "p4_sdhost.c"
                       INCLUDE_DIRS "include"
                       REQUIRES esp_driver_sdmmc sdmmc fatfs vfs)
