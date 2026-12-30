foreach(test IN ITEMS tst_comandotumas tst_modelli tst_tema tst_applicazioni tst_benvenuto)
    add_executable(${test} ${test}.cpp)
    target_link_libraries(${test} PRIVATE tumas-center-core Qt6::Test)
    add_test(NAME ${test} COMMAND ${test})
endforeach()

target_link_libraries(tst_tema PRIVATE Qt6::Quick KF6::Kirigami)
qt_add_resources(tst_tema "aspetto" PREFIX "/" BASE "${PROJECT_SOURCE_DIR}/qml"
    FILES "${PROJECT_SOURCE_DIR}/qml/PaginaAspetto.qml"
)

add_executable(tst_benvenuto_navigazione tst_benvenuto_navigazione.cpp)
target_link_libraries(tst_benvenuto_navigazione PRIVATE
    tumas-center-core Qt6::Quick Qt6::Test KF6::Kirigami
)
qt_add_resources(tst_benvenuto_navigazione "benvenuto" PREFIX "/benvenuto"
    BASE "${PROJECT_SOURCE_DIR}/qml/benvenuto" FILES ${FILE_BENVENUTO}
)
add_test(NAME tst_benvenuto_navigazione COMMAND tst_benvenuto_navigazione)
