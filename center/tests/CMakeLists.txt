foreach(test IN ITEMS tst_comandotumas tst_modelli tst_tema tst_applicazioni tst_benvenuto tst_compat tst_pc tst_librerie tst_migra)
    add_executable(${test} ${test}.cpp)
    target_link_libraries(${test} PRIVATE tumas-center-core Qt6::Test)
    add_test(NAME ${test} COMMAND ${test})
endforeach()

target_link_libraries(tst_tema PRIVATE Qt6::Quick KF6::Kirigami)
qt_add_resources(tst_tema "aspetto" PREFIX "/" BASE "${PROJECT_SOURCE_DIR}/qml"
    FILES "${PROJECT_SOURCE_DIR}/qml/PaginaAspetto.qml"
)

target_link_libraries(tst_applicazioni PRIVATE Qt6::Quick KF6::Kirigami)
qt_add_resources(tst_applicazioni "applicazioni" PREFIX "/" BASE "${PROJECT_SOURCE_DIR}/qml"
    FILES "${PROJECT_SOURCE_DIR}/qml/PaginaApplicazioni.qml"
          "${PROJECT_SOURCE_DIR}/qml/FinestraConferma.qml"
)

target_link_libraries(tst_compat PRIVATE Qt6::Quick KF6::Kirigami)
qt_add_resources(tst_compat "compat" PREFIX "/" BASE "${PROJECT_SOURCE_DIR}/qml"
    FILES "${PROJECT_SOURCE_DIR}/qml/PaginaCompat.qml"
          "${PROJECT_SOURCE_DIR}/qml/FinestraConferma.qml"
)

target_link_libraries(tst_migra PRIVATE Qt6::Quick KF6::Kirigami)
qt_add_resources(tst_migra "migra" PREFIX "/" BASE "${PROJECT_SOURCE_DIR}/qml"
    FILES "${PROJECT_SOURCE_DIR}/qml/PaginaMigra.qml"
          "${PROJECT_SOURCE_DIR}/qml/FinestraConferma.qml"
)

target_link_libraries(tst_pc PRIVATE Qt6::Quick KF6::Kirigami)
qt_add_resources(tst_pc "pc" PREFIX "/" BASE "${PROJECT_SOURCE_DIR}/qml"
    FILES "${PROJECT_SOURCE_DIR}/qml/PaginaPc.qml"
)

target_link_libraries(tst_librerie PRIVATE Qt6::Quick KF6::Kirigami)
qt_add_resources(tst_librerie "librerie" PREFIX "/" BASE "${PROJECT_SOURCE_DIR}/qml"
    FILES "${PROJECT_SOURCE_DIR}/qml/PaginaLibrerie.qml"
          "${PROJECT_SOURCE_DIR}/qml/FinestraConferma.qml"
)

add_executable(tst_benvenuto_navigazione tst_benvenuto_navigazione.cpp)
target_link_libraries(tst_benvenuto_navigazione PRIVATE
    tumas-center-core Qt6::Quick Qt6::Test KF6::Kirigami
)
qt_add_resources(tst_benvenuto_navigazione "benvenuto" PREFIX "/benvenuto"
    BASE "${PROJECT_SOURCE_DIR}/qml/benvenuto" FILES ${FILE_BENVENUTO}
)
add_test(NAME tst_benvenuto_navigazione COMMAND tst_benvenuto_navigazione)

add_executable(tst_tastoinvio tst_tastoinvio.cpp ../src/tastoinvio.cpp)
target_include_directories(tst_tastoinvio PRIVATE "${PROJECT_SOURCE_DIR}/src")
target_link_libraries(tst_tastoinvio PRIVATE Qt6::Quick Qt6::Test)
add_test(NAME tst_tastoinvio COMMAND tst_tastoinvio)
set_tests_properties(tst_tastoinvio PROPERTIES
    ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_CONTROLS_STYLE=Basic"
)

add_executable(tst_operazioni tst_operazioni.cpp)
target_link_libraries(tst_operazioni PRIVATE
    tumas-center-core Qt6::Quick Qt6::Test KF6::Kirigami
)
qt_add_resources(tst_operazioni "qml" PREFIX "/" BASE "${PROJECT_SOURCE_DIR}/qml"
    FILES ${FILE_QML}
)
qt_add_resources(tst_operazioni "benvenuto" PREFIX "/benvenuto"
    BASE "${PROJECT_SOURCE_DIR}/qml/benvenuto" FILES ${FILE_BENVENUTO}
)
add_test(NAME tst_operazioni COMMAND tst_operazioni)
