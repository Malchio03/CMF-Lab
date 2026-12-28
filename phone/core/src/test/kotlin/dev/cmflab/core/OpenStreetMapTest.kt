package dev.cmflab.core

import org.json.JSONObject
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import java.util.Locale

class OpenStreetMapTest {
    @Test
    fun `a route has its points once and starts with the first turn`() {
        val route = corner()
        assertEquals(4, route.points.size)
        assertEquals(listOf(Step(Turn.RIGHT, "Second Street", 2), Step(Turn.ARRIVE, "", 3)), route.steps)
        assertEquals(300.0, distance(route.points[0], route.points[2]), 0.5)
    }

    @Test
    fun `a roundabout has the number of its exit`() {
        val steps = JSONObject(routeJson(
            arrayOf("depart", "", "", listOf(start, at(0, 90))),
            arrayOf("roundabout", "right", "Ring Road", listOf(at(0, 90), at(50, 90))),
            arrayOf("arrive", "", "", listOf(at(50, 90), at(50, 90))),
        ))
        steps.getJSONArray("routes").getJSONObject(0).getJSONArray("legs").getJSONObject(0).getJSONArray("steps")
            .getJSONObject(1).getJSONObject("maneuver").put("exit", 2)
        val step = checkNotNull(OpenStreetMap.route(steps.toString())).steps.first()
        assertEquals(Step(Turn.ROUNDABOUT, "Ring Road", 1, exit = 2), step)
        assertEquals(listOf("(2) Ring Road", "(2)", "Ring Road"), listOf(step, step.copy(street = ""), step.copy(exit = 0)).map { it.label })
    }

    @Test
    fun `the published example of the encoding is read`() {
        // from Google's description, which has five decimals where the routing server uses six
        val places = OpenStreetMap.polyline("_p~iF~ps|U_ulLnnqC_mqNvxq`@")
        assertEquals(listOf(Place(3.85, -12.02), Place(4.07, -12.095), Place(4.3252, -12.6453)), places)
    }

    @Test
    fun `anything unexpected is no answer`() {
        for (json in listOf("", "<html>busy</html>", "{}", "[]", """{"code":"NoRoute","routes":[]}""", """{"routes":[{"legs":[]}]}""")) {
            assertNull(OpenStreetMap.route(json), json)
            assertNull(OpenStreetMap.streets(json), json)
        }
        assertNull(OpenStreetMap.places("{}"))
        assertNull(OpenStreetMap.route(routeJson(arrayOf("depart", "", "", listOf(start)), arrayOf("arrive", "", "", listOf(start)))))
        assertNull(OpenStreetMap.route(routeJson(arrayOf("depart", "", "", listOf(start, at(5, 5))))), "it never arrives")
    }

    @Test
    fun `places have a short name and the whole address`() {
        fun place(name: String, address: String) = """{"lat":"45.1","lon":"9.2","name":"$name","display_name":"$address"}"""
        val (theatre, house) = checkNotNull(OpenStreetMap.places("[${place("Teatro", "Teatro, Piazza Uno, Prova")},${place("", "5, Via Due, Prova, Italia")}]"))
        assertEquals(Destination("Teatro", Place(45.1, 9.2), "Teatro, Piazza Uno, Prova"), theatre)
        assertEquals("5 Via Due", house.name)
    }

    @Test
    fun `streets have a rank`() {
        fun way(kind: String) = """{"type":"way","tags":{"highway":"$kind"},"geometry":[{"lat":1,"lon":2},{"lat":1.5,"lon":2}]}"""
        val streets = checkNotNull(OpenStreetMap.streets("""{"elements":[${way("primary")},${way("residential")},${way("path")},${way("new")}]}"""))
        assertEquals(listOf(0, 1, 2, 2), streets.map { it.rank })
        assertEquals(listOf(Place(1.0, 2.0), Place(1.5, 2.0)), streets[0].points)
        assertEquals("", streets[0].name)
        assertEquals("Via Uno", OpenStreetMap.streets("""{"elements":[${way("primary\",\"name\":\"Via Uno")}]}""")?.single()?.name)
    }

    @Test
    fun `requests are the same in every language and escape what the user typed`() {
        val before = Locale.getDefault()
        try {
            Locale.setDefault(Locale.ITALY)
            assertEquals(
                "https://r/routed-foot/route/v1/foot/9.189980,45.464200;9.200000,45.500000?overview=false&geometries=polyline6&steps=true",
                OpenStreetMap.routeUrl("https://r", Place(45.4642, 9.18998), Place(45.5, 9.2), Travel.FOOT),
            )
        } finally {
            Locale.setDefault(before)
        }
        val area = Area(Place(45.0, 9.0), 1000.0)
        assertTrue("footway" in OpenStreetMap.streetsForm(area, Travel.FOOT))
        assertTrue("path" in OpenStreetMap.streetsForm(area, Travel.BIKE))
        assertTrue("path" !in OpenStreetMap.streetsForm(area, Travel.CAR))
        assertTrue(OpenStreetMap.searchUrl("https://s", "Caffè & co", "it").endsWith("&q=Caff%C3%A8+%26+co"))
    }
}
