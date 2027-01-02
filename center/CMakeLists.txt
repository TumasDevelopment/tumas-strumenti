cmake_minimum_required(VERSION 3.21)
project(tumas-center VERSION 0.3.4 LANGUAGES CXX)

include(GNUInstallDirs)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS Core Gui Qml Quick Test Widgets QuickControls2)
find_package(ECM REQUIRED NO_MODULE)
list(APPEND CMAKE_MODULE_PATH "${ECM_MODULE_PATH}")
find_package(KF6 REQUIRED COMPONENTS Kirigami)

add_library(tumas-center-core STATIC
    src/comandotumas.cpp
    src/modelli.cpp
    src/statobenvenuto.cpp
)
target_include_directories(tumas-center-core PUBLIC "${CMAKE_CURRENT_SOURCE_DIR}/src")
target_link_libraries(tumas-center-core PUBLIC Qt6::Core)

add_executable(tumas-center src/main.cpp src/tastoinvio.cpp)
target_link_libraries(tumas-center PRIVATE
    tumas-center-core Qt6::Gui Qt6::Qml Qt6::Quick Qt6::Widgets Qt6::QuickControls2 KF6::Kirigami
)

file(GLOB FILE_QML CONFIGURE_DEPENDS "${CMAKE_CURRENT_SOURCE_DIR}/qml/*.qml")
qt_add_resources(tumas-center "qml" PREFIX "/" BASE "${CMAKE_CURRENT_SOURCE_DIR}/qml" FILES ${FILE_QML})

add_executable(tumas-benvenuto src/benvenuto.cpp src/tastoinvio.cpp)
target_link_libraries(tumas-benvenuto PRIVATE
    tumas-center-core Qt6::Gui Qt6::Qml Qt6::Quick Qt6::Widgets Qt6::QuickControls2 KF6::Kirigami
)

file(GLOB FILE_BENVENUTO CONFIGURE_DEPENDS
    "${CMAKE_CURRENT_SOURCE_DIR}/qml/benvenuto/*.qml"
    "${CMAKE_CURRENT_SOURCE_DIR}/qml/benvenuto/*.json"
)
qt_add_resources(tumas-benvenuto "benvenuto" PREFIX "/benvenuto"
    BASE "${CMAKE_CURRENT_SOURCE_DIR}/qml/benvenuto" FILES ${FILE_BENVENUTO}
)

install(TARGETS tumas-center RUNTIME DESTINATION ${CMAKE_INSTALL_BINDIR})
install(FILES net.tumas.Center.desktop DESTINATION ${CMAKE_INSTALL_DATADIR}/applications)
install(TARGETS tumas-benvenuto RUNTIME DESTINATION ${CMAKE_INSTALL_BINDIR})
install(FILES net.tumas.Benvenuto.desktop DESTINATION ${CMAKE_INSTALL_DATADIR}/applications)

set(BENVENUTO_SYSCONFDIR "${CMAKE_INSTALL_SYSCONFDIR}")
if(CMAKE_INSTALL_PREFIX STREQUAL "/usr")
    # GNUInstallDirs risolve /etc per /usr anche con CMake precedente a 4.1.
    set(BENVENUTO_SYSCONFDIR "${CMAKE_INSTALL_FULL_SYSCONFDIR}")
endif()
install(FILES net.tumas.Benvenuto-autostart.desktop
    DESTINATION "${BENVENUTO_SYSCONFDIR}/xdg/autostart"
    RENAME net.tumas.Benvenuto.desktop)

include(CTest)
if(BUILD_TESTING)
    target_compile_definitions(tumas-center-core PRIVATE TUMAS_SOSTITUZIONE_PER_TEST)
    add_subdirectory(tests)
endif()
